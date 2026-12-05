//! Criterion 11 of `specs/0170-qr-studio`: every valid vector is generated as a typed QR code, drawn
//! at 10 pixels per module and read back by the independent decoder (`rqrr`); the decoded text is the
//! payload byte for byte. The capacity limit is exact: 2,331 bytes at M builds, one more is refused.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use curvyo_codes_core::content::{Contact, Content, ContentType, build};
use curvyo_codes_core::{EcLevel, encode};
use curvyo_extension_core::{Edit, Generated, ParamKind, ParamValue};
use support::{choice, decode, generate_from, params, paths, raster};

use super::content_goldens::{fields_of_file, vectors};

/// The generator's answer for the typed fields of a vector, after a type pick.
fn typed(ty: ContentType, fields: &[(&str, ParamValue)]) -> Generated {
    let mut overrides = vec![("content_type", choice(ty.id()))];
    let schema = support::schema();
    for (key, value) in fields {
        // The vector files hold a choice as its id; the stored value is a choice.
        let is_choice = schema
            .iter()
            .any(|param| param.key == *key && matches!(param.kind, ParamKind::Choice { .. }));
        let stored = match value {
            ParamValue::Text(id) if is_choice => choice(id),
            other => other.clone(),
        };
        overrides.push((key, stored));
    }
    generate_from(&params(&overrides), Some(Edit::Param("content_type")))
}

fn read_back(generated: &Generated, payload: &str) -> Option<String> {
    let width = encode(payload, EcLevel::M).unwrap().width();
    decode(raster(paths(generated), 1.0, width, 4, 10, false))
}

#[test]
fn every_valid_vector_is_drawn_and_read_back_byte_for_byte() {
    let all = vectors("valid");
    for vector in &all {
        let stored = fields_of_file(&vector.path);
        let fields: Vec<(&str, ParamValue)> = stored
            .iter()
            .map(|(key, value)| (key.as_str(), value.clone()))
            .collect();
        let payload = std::fs::read_to_string(vector.path.with_extension("payload")).unwrap();
        let generated = typed(vector.ty, &fields);
        assert!(
            !generated.parts.is_empty(),
            "{}/{} was refused: {:?}",
            vector.ty.id(),
            vector.name,
            generated.warnings
        );
        assert_eq!(
            generated.params["content"],
            serde_json::json!({ "text": payload }),
            "{}/{}",
            vector.ty.id(),
            vector.name
        );
        assert_eq!(
            read_back(&generated, &payload).as_deref(),
            Some(payload.as_str()),
            "{}/{} read back",
            vector.ty.id(),
            vector.name
        );
    }
    assert!(all.len() >= 30);
}

/// A payload of exactly `bytes` bytes for each type (capacity at M: 2,331).
fn at_size(ty: ContentType, bytes: usize) -> Option<Content> {
    Some(match ty {
        ContentType::Text => Content::Text {
            text: "a".repeat(bytes),
        },
        ContentType::Url => Content::Url {
            address: format!(
                "https://e.org/{}",
                "a".repeat(bytes - "https://e.org/".len())
            ),
        },
        ContentType::Phone => Content::Phone {
            // `#` keeps the encoder out of its digits-only mode, whose capacity is not in bytes.
            number: format!("1{}", "#".repeat(bytes - "tel:1".len())),
        },
        ContentType::Email => Content::Email {
            to: "a@b.de".into(),
            cc: String::new(),
            bcc: String::new(),
            subject: String::new(),
            body: "a".repeat(bytes - "mailto:a@b.de?body=".len()),
        },
        ContentType::Sms => Content::Sms {
            number: "+4912".into(),
            message: "a".repeat(bytes - "sms:+4912?body=".len()),
        },
        ContentType::File => Content::File {
            url: format!(
                "https://e.org/{}",
                "a".repeat(bytes - "https://e.org/".len())
            ),
            label: String::new(),
        },
        ContentType::Media => Content::Media {
            url: format!(
                "https://e.org/{}",
                "a".repeat(bytes - "https://e.org/".len())
            ),
        },
        ContentType::Json => Content::Json {
            text: "a".repeat(bytes),
            validate: false,
        },
        // A network, a place, an event, a transfer (331 bytes at most), a Bitcoin link, a profile, a
        // product code or a smart home link is far below the capacity or cannot grow to it; a card
        // reaches it with a long note.
        ContentType::Wifi
        | ContentType::Location
        | ContentType::Calendar
        | ContentType::Payment
        | ContentType::Crypto
        | ContentType::Social
        | ContentType::Product
        | ContentType::SmartHome => return None,
        ContentType::Contact => return card_at_size(bytes),
    })
}

/// A card of exactly `bytes` bytes: a note and a title of lengths found by search, since each fold
/// adds three bytes at once.
fn card_at_size(bytes: usize) -> Option<Content> {
    for title in 0..8 {
        for note in (bytes.saturating_sub(120)..bytes).rev() {
            let mut card = Contact::empty();
            "A".clone_into(&mut card.given);
            card.title = "t".repeat(title);
            card.note = "n".repeat(note);
            if build(&Content::Contact(Box::new(card.clone()))).is_ok_and(|p| p.text.len() == bytes)
            {
                return Some(Content::Contact(Box::new(card)));
            }
        }
    }
    None
}

#[test]
fn the_capacity_is_exact_for_every_type_and_one_byte_over_keeps_the_last_valid_code() {
    for ty in ContentType::ALL {
        let Some(fits) = at_size(ty, 2331) else {
            continue;
        };
        let over = at_size(ty, 2332).expect("a size one over");
        assert_eq!(build(&fits).unwrap().text.len(), 2331, "{}", ty.id());
        assert_eq!(build(&over).unwrap().text.len(), 2332, "{}", ty.id());
        let fields: Vec<(&str, ParamValue)> = curvyo_codes_core::content::fields_of(&fits)
            .into_iter()
            .collect();
        let drawn = typed(ty, &fields);
        assert!(!drawn.parts.is_empty(), "{} at the capacity", ty.id());
        assert_eq!(
            drawn.params["content"]["text"].as_str().unwrap().len(),
            2331
        );
        let fields: Vec<(&str, ParamValue)> = curvyo_codes_core::content::fields_of(&over)
            .into_iter()
            .collect();
        let refused = typed(ty, &fields);
        assert!(refused.parts.is_empty(), "{} one byte over", ty.id());
        assert_eq!(refused.warnings[0].id, "content_too_long");
        assert_eq!(
            refused.warnings[0]
                .value
                .as_ref()
                .and_then(ParamValue::count),
            Some(2332)
        );
        assert_eq!(
            refused.params["content"]["text"], "https://example.com",
            "the last valid payload"
        );
    }
}

#[test]
fn the_text_at_the_exact_capacity_reads_back() {
    let payload = "a".repeat(2331);
    let drawn = typed(
        ContentType::Text,
        &[("text_text", ParamValue::Text(payload.clone()))],
    );
    assert_eq!(read_back(&drawn, &payload), Some(payload));
}
