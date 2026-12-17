//! One discovered `OpenID` provider as the `openidconnect` crate sees it (ADR k68q note 2026-12-14
//! decision 8): its authorization URL, and the verified claims behind a code.
//!
//! Only what ours decides is written here: which algorithms and keys are used, the time, the
//! `iat` window, the nonce by digest, the transport rule, which claims are read.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Duration;

use chrono::{DateTime, Utc};
use curvyo_account_core::Secret;
use curvyo_account_core::callback::{self, auth_time_ok, iat_ok, subject_ok};
use curvyo_account_core::claims::Claims;
use curvyo_account_core::jwks::{JwksRefresh, jwk_allowed};
use curvyo_account_core::transaction::Transaction;
use openidconnect::core::{
    CoreAuthDisplay, CoreAuthPrompt, CoreClaimName, CoreClaimType, CoreClientAuthMethod,
    CoreErrorResponseType, CoreGenderClaim, CoreGrantType, CoreJsonWebKey, CoreJsonWebKeySet,
    CoreJweContentEncryptionAlgorithm, CoreJweKeyManagementAlgorithm, CoreJwsSigningAlgorithm,
    CoreResponseMode, CoreResponseType, CoreRevocableToken, CoreRevocationErrorResponse,
    CoreSubjectIdentifierType, CoreTokenIntrospectionResponse, CoreTokenType,
};
use openidconnect::{
    AdditionalClaims, AdditionalProviderMetadata, AuthType, AuthenticationFlow, AuthorizationCode,
    ClaimsVerificationError, ClientId, ClientSecret, CsrfToken, DiscoveryError,
    EmptyExtraTokenFields, EndpointMaybeSet, EndpointNotSet, EndpointSet, IdTokenClaims,
    IdTokenFields, IdTokenVerifier, IssuerUrl, JsonWebKeySet, JsonWebKeySetUrl, Nonce,
    PkceCodeChallenge, PkceCodeVerifier, ProviderMetadata, RedirectUrl, RequestTokenError, Scope,
    SignatureVerificationError, StandardErrorResponse, StandardTokenResponse, TokenResponse,
};
use serde::{Deserialize, Serialize};

use crate::clock;
use crate::config_accounts::OidcProvider;
use crate::oidc_http::{HttpError, Transport};

/// The claims beyond the standard ones; only the configured group claim is ever read.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct Extra {
    #[serde(flatten)]
    claims: BTreeMap<String, serde_json::Value>,
}

impl AdditionalClaims for Extra {}

/// What the discovery document says beyond the standard fields: RFC 9207.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct Rfc9207 {
    #[serde(default)]
    authorization_response_iss_parameter_supported: bool,
}

impl AdditionalProviderMetadata for Rfc9207 {}

type Metadata = ProviderMetadata<
    Rfc9207,
    CoreAuthDisplay,
    CoreClientAuthMethod,
    CoreClaimName,
    CoreClaimType,
    CoreGrantType,
    CoreJweContentEncryptionAlgorithm,
    CoreJweKeyManagementAlgorithm,
    CoreJsonWebKey,
    CoreResponseMode,
    CoreResponseType,
    CoreSubjectIdentifierType,
>;

type Fields = IdTokenFields<
    Extra,
    EmptyExtraTokenFields,
    CoreGenderClaim,
    CoreJweContentEncryptionAlgorithm,
    CoreJwsSigningAlgorithm,
>;

type Tokens = StandardTokenResponse<Fields, CoreTokenType>;

type Client = openidconnect::Client<
    Extra,
    CoreAuthDisplay,
    CoreGenderClaim,
    CoreJweContentEncryptionAlgorithm,
    CoreJsonWebKey,
    CoreAuthPrompt,
    StandardErrorResponse<CoreErrorResponseType>,
    Tokens,
    CoreTokenIntrospectionResponse,
    CoreRevocableToken,
    CoreRevocationErrorResponse,
    EndpointSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointMaybeSet,
    EndpointMaybeSet,
>;

/// Why a provider cannot be used; its text is the operator's start line (UX notes 14.7).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum DiscoveryFailure {
    /// The call failed.
    #[error("{0}")]
    Call(HttpError),
    /// The answer is not an `OpenID` discovery document.
    #[error("not an OpenID discovery document")]
    NotDiscovery,
    /// The document names another issuer.
    #[error("it names the issuer {named}, not {expected}")]
    Issuer {
        /// The issuer the document names.
        named: String,
        /// The configured issuer.
        expected: String,
    },
    /// An endpoint the document names is not `https`, or the token endpoint is missing.
    #[error("it names an endpoint that is not https, or none for tokens")]
    Endpoint,
}

/// What went wrong in the exchange of a code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ExchangeError {
    /// The provider could not be reached, or failed on its side (5xx): no failure of the person.
    Unreachable(HttpError),
    /// The token endpoint refused the code, or its answer is not a token response.
    Token,
    /// The ID token is absent or a check of it failed.
    IdToken,
    /// A deletion's ID token is fine but its `auth_time` is missing or older than 300 s (or in
    /// the future): the provider did not sign the person in again.
    NotFresh,
}

/// The keys a provider signs with, and when they were last fetched.
struct Keys {
    set: CoreJsonWebKeySet,
    refresh: JwksRefresh,
}

/// A provider whose discovery succeeded.
pub(crate) struct Ready {
    client: Client,
    issuer: IssuerUrl,
    client_id: ClientId,
    jwks_uri: JsonWebKeySetUrl,
    iss_announced: bool,
    scopes: Vec<String>,
    group_claim: Option<String>,
    keys: Mutex<Keys>,
    transport: Transport,
}

/// The keys of `set` that pass the key rule, as a set again.
fn filtered(set: &CoreJsonWebKeySet) -> CoreJsonWebKeySet {
    let allowed =
        |key: &&CoreJsonWebKey| serde_json::to_value(key).is_ok_and(|value| jwk_allowed(&value));
    JsonWebKeySet::new(set.keys().iter().filter(allowed).cloned().collect())
}

/// The most characters of a provider's text that reach the log.
const NAMED_SHOWN: usize = 200;

/// A text the provider sent, for the log: control characters print as `?`, at most
/// [`NAMED_SHOWN`] characters.
fn printable(text: &str) -> String {
    text.chars()
        .take(NAMED_SHOWN)
        .map(|c| if c.is_control() { '?' } else { c })
        .collect()
}

fn failure_of(error: DiscoveryError<HttpError>, expected: &str) -> DiscoveryFailure {
    match error {
        DiscoveryError::Request(e) => DiscoveryFailure::Call(e),
        DiscoveryError::Validation(message) => DiscoveryFailure::Issuer {
            named: printable(message.split('`').nth(1).unwrap_or_default()),
            expected: expected.to_owned(),
        },
        _ => DiscoveryFailure::NotDiscovery,
    }
}

/// The time the verifier reads: ours.
fn verifier_time() -> DateTime<Utc> {
    let seconds = i64::try_from(clock::now().0).unwrap_or(i64::MAX);
    DateTime::from_timestamp(seconds, 0).unwrap_or(DateTime::UNIX_EPOCH)
}

impl Ready {
    /// Takes over when `old`, an earlier discovery of the same provider, fetched the key set for
    /// an unknown `kid`, so a new discovery does not reopen the 5-minute rule.
    pub(crate) fn keep_refresh_of(&mut self, old: &Self) {
        let refresh = old.keys.lock().ok().map(|keys| keys.refresh);
        if let (Some(refresh), Ok(keys)) = (refresh, self.keys.get_mut()) {
            keys.refresh = refresh;
        }
    }

    /// Reads the discovery document and the key set of `config` and checks every address in it.
    ///
    /// # Errors
    /// [`DiscoveryFailure`].
    pub(crate) fn discover(
        config: &OidcProvider,
        transport: Transport,
        redirect: &str,
    ) -> Result<Self, DiscoveryFailure> {
        let issuer =
            IssuerUrl::new(config.issuer.clone()).map_err(|_| DiscoveryFailure::NotDiscovery)?;
        let call = |request| transport.call(request);
        let mut metadata =
            Metadata::discover(&issuer, &call).map_err(|e| failure_of(e, &config.issuer))?;
        let token_ok = metadata
            .token_endpoint()
            .is_some_and(|url| transport.allows(url.as_str()));
        if !transport.allows(metadata.authorization_endpoint().as_str()) || !token_ok {
            return Err(DiscoveryFailure::Endpoint);
        }
        let jwks_uri = metadata.jwks_uri().clone();
        let keys = filtered(metadata.jwks());
        metadata = metadata.set_jwks(keys.clone());
        let iss_announced = metadata
            .additional_metadata()
            .authorization_response_iss_parameter_supported;
        let only_post = metadata
            .token_endpoint_auth_methods_supported()
            .is_some_and(|m| {
                m.contains(&CoreClientAuthMethod::ClientSecretPost)
                    && !m.contains(&CoreClientAuthMethod::ClientSecretBasic)
            });
        let client_id = ClientId::new(config.client_id.clone());
        let redirect =
            RedirectUrl::new(redirect.to_owned()).map_err(|_| DiscoveryFailure::NotDiscovery)?;
        let mut client = Client::from_provider_metadata(
            metadata,
            client_id.clone(),
            Some(ClientSecret::new(config.client_secret.expose().to_owned())),
        )
        .set_redirect_uri(redirect);
        if only_post {
            client = client.set_auth_type(AuthType::RequestBody);
        }
        // The fetch of the discovery is not counted against the 5-minute rule: the first unknown
        // `kid` after the start is fetched for, the next ones wait (build notes of b1).
        let refresh = JwksRefresh::default();
        Ok(Self {
            client,
            issuer,
            client_id,
            jwks_uri,
            iss_announced,
            scopes: config.scopes.clone(),
            group_claim: config.group_claim.clone(),
            keys: Mutex::new(Keys { set: keys, refresh }),
            transport,
        })
    }

    /// The issuer as configured.
    pub(crate) fn issuer_text(&self) -> &str {
        self.issuer.as_str()
    }

    /// The URL the person is sent to: the code flow with our `state`, `nonce` and the S256
    /// challenge of our verifier.
    pub(crate) fn authorization_url(&self, transaction: &Transaction) -> String {
        let state = CsrfToken::new(transaction.state.to_text());
        let nonce = Nonce::new(transaction.nonce.to_text());
        let challenge = PkceCodeChallenge::from_code_verifier_sha256(&PkceCodeVerifier::new(
            transaction.verifier.to_text(),
        ));
        let mut request = self
            .client
            .authorize_url(
                AuthenticationFlow::<CoreResponseType>::AuthorizationCode,
                move || state,
                move || nonce,
            )
            .set_pkce_challenge(challenge);
        if transaction.intent.fresh_account().is_some() {
            // A deletion or an act on the old cloud space needs the person's sign-in now, not a
            // session the provider still holds.
            request = request
                .add_prompt(CoreAuthPrompt::Login)
                .set_max_age(Duration::ZERO);
        }
        for scope in self.scopes.iter().filter(|s| *s != "openid") {
            request = request.add_scope(Scope::new(scope.clone()));
        }
        request.url().0.to_string()
    }

    /// Redeems `code` for the ID token of `transaction` and verifies it; blocking, at most two
    /// key-set fetches and one token call, each within 10 s.
    ///
    /// # Errors
    /// [`ExchangeError`].
    pub(crate) fn exchange(
        &self,
        code: &str,
        transaction: &Transaction,
    ) -> Result<Claims, ExchangeError> {
        let status = Cell::new(0_u16);
        let call = |request| {
            let response = self.transport.call(request)?;
            status.set(response.status().as_u16());
            Ok::<_, HttpError>(response)
        };
        let request = self
            .client
            .exchange_code(AuthorizationCode::new(code.to_owned()))
            .map_err(|_| ExchangeError::Token)?
            .set_pkce_verifier(PkceCodeVerifier::new(transaction.verifier.to_text()));
        let tokens = request.request(&call).map_err(|e| match e {
            RequestTokenError::Request(http) => ExchangeError::Unreachable(http),
            _ if status.get() >= 500 => ExchangeError::Unreachable(HttpError::Connection),
            _ => ExchangeError::Token,
        })?;
        let id_token = tokens.id_token().ok_or(ExchangeError::IdToken)?;
        let nonce = |received: Option<&Nonce>| match received {
            Some(n) if transaction.nonce.matches_text(n.secret()) => Ok(()),
            _ => Err("the nonce is not the one sent".to_owned()),
        };
        let fresh = transaction.intent.fresh_account().is_some();
        let verifier = |keys: &CoreJsonWebKeySet| self.verifier(keys, fresh);
        let claims = match id_token.claims(&verifier(&self.current_keys()), nonce) {
            Err(ClaimsVerificationError::SignatureVerification(
                SignatureVerificationError::NoMatchingKey,
            )) if self.refetch() => id_token
                .claims(&verifier(&self.current_keys()), nonce)
                .map_err(|e| exchange_error(&e))?,
            other => other.map_err(|e| exchange_error(&e))?,
        };
        self.read(claims)
    }

    fn current_keys(&self) -> CoreJsonWebKeySet {
        self.keys.lock().map_or_else(
            |poisoned| poisoned.into_inner().set.clone(),
            |k| k.set.clone(),
        )
    }

    /// The verifier: RS256 and ES256 only, our clock, our `iat` window, the filtered keys.
    /// With `fresh` (a deletion) it also requires `auth_time` within 300 s of now.
    fn verifier<'a>(
        &self,
        keys: &CoreJsonWebKeySet,
        fresh: bool,
    ) -> IdTokenVerifier<'a, CoreJsonWebKey> {
        let verifier = IdTokenVerifier::new_public_client(
            self.client_id.clone(),
            self.issuer.clone(),
            keys.clone(),
        )
        .set_allowed_algs([
            CoreJwsSigningAlgorithm::RsaSsaPkcs1V15Sha256,
            CoreJwsSigningAlgorithm::EcdsaP256Sha256,
        ])
        .set_time_fn(verifier_time)
        .set_issue_time_verifier_fn(|iat| {
            if iat_ok(iat.timestamp(), clock::now()) {
                Ok(())
            } else {
                Err("the token was not issued within the window".to_owned())
            }
        });
        if fresh {
            verifier.set_auth_time_verifier_fn(|auth_time| {
                if auth_time_ok(auth_time.map(|t| t.timestamp()), clock::now()) {
                    Ok(())
                } else {
                    Err("the person did not sign in just now".to_owned())
                }
            })
        } else {
            verifier
        }
    }

    /// Fetches the key set again when the 5-minute rule allows it; whether the set was replaced.
    fn refetch(&self) -> bool {
        let allowed = match self.keys.lock() {
            Ok(mut keys) => keys.refresh.allow(clock::now()),
            Err(_) => false,
        };
        if !allowed {
            return false;
        }
        let call = |request| self.transport.call(request);
        let Ok(fresh) = CoreJsonWebKeySet::fetch(&self.jwks_uri, &call) else {
            return false;
        };
        match self.keys.lock() {
            Ok(mut keys) => {
                keys.set = filtered(&fresh);
                true
            }
            Err(_) => false,
        }
    }

    /// The claims we keep: `sub` of the allowed form, the name, the e-mail, the groups.
    fn read(
        &self,
        claims: &IdTokenClaims<Extra, CoreGenderClaim>,
    ) -> Result<Claims, ExchangeError> {
        let subject = claims.subject().as_str();
        // The crate leaves `azp` alone (its check is commented out upstream): a token issued to
        // another party is refused here. Several audiences never reach this point; the verifier
        // trusts no other audience.
        let other_party = claims
            .authorized_party()
            .is_some_and(|party| *party != self.client_id);
        if !subject_ok(subject) || other_party {
            return Err(ExchangeError::IdToken);
        }
        Ok(Claims {
            subject: subject.to_owned(),
            preferred_username: claims.preferred_username().map(|n| n.as_str().to_owned()),
            email: claims.email().map(|e| e.as_str().to_owned()),
            email_verified: claims.email_verified(),
            groups: self.groups(claims.additional_claims()),
        })
    }

    /// The values of the configured group claim: a string, or the strings of an array.
    fn groups(&self, extra: &Extra) -> Vec<String> {
        let Some(value) = self
            .group_claim
            .as_ref()
            .and_then(|name| extra.claims.get(name))
        else {
            return Vec::new();
        };
        match value {
            serde_json::Value::String(one) => vec![one.clone()],
            serde_json::Value::Array(many) => many
                .iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect(),
            _ => Vec::new(),
        }
    }
}

/// What a failed check of the ID token means for the exchange.
fn exchange_error(error: &ClaimsVerificationError) -> ExchangeError {
    match error {
        ClaimsVerificationError::InvalidAuthTime(_) => ExchangeError::NotFresh,
        _ => ExchangeError::IdToken,
    }
}

/// The checks of a callback's query that are ours, against the transaction and this provider.
pub(crate) fn check_query(
    query: &callback::Query<'_>,
    state: &Secret,
    ready: &Ready,
) -> Result<(), callback::CallbackError> {
    callback::check_query(query, state, ready.issuer.as_str(), ready.iss_announced)
}

#[cfg(test)]
#[path = "oidc_tests.rs"]
mod oidc_tests;
