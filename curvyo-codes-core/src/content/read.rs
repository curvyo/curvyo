//! Payload to fields: the lenient reader a type pick and the scanner line use, and the exact one an
//! Edit raw commit uses (`build(read_exact(x)) == x`, byte for byte).

use super::uri::{lf, percent_decode, split_scheme};
use super::{
    Content, ContentType, Product, ProductMode, bip21, build, epc, ical, import, location, wifi,
};

/// The fields `ty` finds in `payload`, `None` when it finds none (a fresh form). Lenient: a field
/// the type cannot place is left out, so `build` of the result may differ from `payload`.
#[must_use]
pub fn read(ty: ContentType, payload: &str) -> Option<Content> {
    match ty {
        ContentType::Text => Some(Content::Text {
            text: payload.to_owned(),
        }),
        ContentType::Url => (split_scheme(payload).is_some()
            && !payload.chars().any(|c| c.is_whitespace() || c.is_control()))
        .then(|| Content::Url {
            address: payload.to_owned(),
        }),
        ContentType::Phone => read_phone(payload),
        ContentType::Email => read_email(payload),
        ContentType::Sms => read_sms(payload),
        ContentType::Wifi => {
            wifi::read(payload).map(|(ssid, security, password, hidden)| Content::Wifi {
                ssid,
                security,
                password,
                hidden,
            })
        }
        ContentType::Contact => {
            import(payload).map(|found| Content::Contact(Box::new(found.contact)))
        }
        ContentType::Payment => {
            epc::read(payload).map(|transfer| Content::Payment(Box::new(transfer)))
        }
        ContentType::Crypto => bip21::read(payload).map(Content::Crypto),
        ContentType::Media => web(payload).then(|| Content::Media {
            url: payload.to_owned(),
        }),
        ContentType::File => web(payload).then(|| Content::File {
            url: payload.to_owned(),
            label: String::new(),
        }),
        ContentType::SmartHome => web(payload).then(|| Content::SmartHome {
            deep: !payload.to_ascii_lowercase().starts_with("http"),
            address: payload.to_owned(),
        }),
        ContentType::Social => web(payload).then(|| Content::Social {
            platform: "other".to_owned(),
            profile: payload.to_owned(),
        }),
        ContentType::Product => {
            let digits = payload.chars().all(|c| c.is_ascii_digit()) && !payload.is_empty();
            if digits {
                let mut product = Product::empty();
                product.mode = ProductMode::Gtin;
                payload.clone_into(&mut product.gtin);
                Some(Content::Product(Box::new(product)))
            } else {
                web(payload).then(|| {
                    let mut product = Product::empty();
                    payload.clone_into(&mut product.url);
                    Content::Product(Box::new(product))
                })
            }
        }
        ContentType::Calendar => {
            ical::read(payload).map(|event| Content::Calendar(Box::new(event)))
        }
        ContentType::Json => (super::json_error(payload).is_none()).then(|| Content::Json {
            text: payload.to_owned(),
            validate: true,
        }),
        ContentType::Location => {
            location::read(payload).map(|(latitude, longitude, mode, map, label)| {
                Content::Location {
                    latitude,
                    longitude,
                    mode,
                    map,
                    label,
                }
            })
        }
    }
}

/// The fields `ty` reads from `payload` only when building them gives exactly `payload` again.
#[must_use]
pub fn read_exact(ty: ContentType, payload: &str) -> Option<Content> {
    let content = read(ty, payload)?;
    build(&content)
        .is_ok_and(|built| built.text == payload)
        .then_some(content)
}

fn strip_scheme<'a>(payload: &'a str, scheme: &str) -> Option<&'a str> {
    let (found, rest) = split_scheme(payload)?;
    found.eq_ignore_ascii_case(scheme).then_some(rest)
}

fn read_phone(payload: &str) -> Option<Content> {
    if let Some(rest) = strip_scheme(payload, "tel") {
        return Some(Content::Phone {
            number: percent_decode(rest),
        });
    }
    let plain = payload.chars().any(|c| c.is_ascii_digit())
        && payload
            .chars()
            .all(|c| c.is_ascii_digit() || c.is_whitespace() || "+*#()./-".contains(c));
    plain.then(|| Content::Phone {
        number: payload.to_owned(),
    })
}

fn read_email(payload: &str) -> Option<Content> {
    let rest = strip_scheme(payload, "mailto")?;
    let (to, query) = rest.split_once('?').unwrap_or((rest, ""));
    let mut mail = Content::Email {
        to: percent_decode(to),
        cc: String::new(),
        bcc: String::new(),
        subject: String::new(),
        body: String::new(),
    };
    if let Content::Email {
        cc,
        bcc,
        subject,
        body,
        ..
    } = &mut mail
    {
        for pair in query.split('&') {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            let value = lf(&percent_decode(value));
            match name.to_ascii_lowercase().as_str() {
                "cc" => *cc = value,
                "bcc" => *bcc = value,
                "subject" => *subject = value,
                "body" => *body = value,
                _ => {}
            }
        }
    }
    Some(mail)
}

fn read_sms(payload: &str) -> Option<Content> {
    let rest = strip_scheme(payload, "sms")?;
    let (number, query) = rest.split_once('?').unwrap_or((rest, ""));
    let message = query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(name, _)| name.eq_ignore_ascii_case("body"))
        .map(|(_, value)| lf(&percent_decode(value)))
        .unwrap_or_default();
    Some(Content::Sms {
        number: percent_decode(number),
        message,
    })
}

/// Whether `payload` is one address with a scheme and no white space.
fn web(payload: &str) -> bool {
    split_scheme(payload).is_some() && !payload.chars().any(|c| c.is_whitespace() || c.is_control())
}
