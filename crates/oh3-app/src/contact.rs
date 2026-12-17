//! How an email address and a phone number look and sound when they have no label of their own: an icon in front, and
//! the field's name for a screen reader instead of the icon.

use egui_phosphor::regular::{ENVELOPE_SIMPLE, PHONE};
use oh3_core::CustomerDetails;
use rust_i18n::t;

/// What a contact value is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Email,
    Phone,
}

impl Kind {
    /// What tells the fact of this kind from the other in an id.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Kind::Email => "email",
            Kind::Phone => "phone",
        }
    }
}

/// The icon font's glyph for `kind`.
pub(crate) fn glyph(kind: Kind) -> &'static str {
    match kind {
        Kind::Email => ENVELOPE_SIMPLE,
        Kind::Phone => PHONE,
    }
}

/// The name of `kind` in the current language, which a screen reader says for the icon.
pub(crate) fn name(kind: Kind) -> String {
    match kind {
        Kind::Email => t!("customer.email"),
        Kind::Phone => t!("customer.phone"),
    }
    .into_owned()
}

/// `value` of `kind` as a screen reader says it: the name, a space, the value.
pub(crate) fn spoken(kind: Kind, value: &str) -> String {
    format!("{} {value}", name(kind))
}

/// A customer's contact values as one line of text: `shown` with the icons, `spoken` with the names.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Line {
    pub shown: String,
    pub spoken: String,
}

/// The email and then the phone number of `details`, those that are not empty; both texts are empty when neither is
/// there. The email first: it tells a customer apart best.
pub(crate) fn line(details: &CustomerDetails) -> Line {
    in_order(details, [Kind::Email, Kind::Phone])
}

/// As [`line()`], but the phone number first: where a customer is shown because of their phone, as in the
/// similar-customers warning, a long email cut at the edge must not take the phone with it.
pub(crate) fn phone_first(details: &CustomerDetails) -> Line {
    in_order(details, [Kind::Phone, Kind::Email])
}

/// The values of `details` of the `kinds`, in that order, those that are not empty.
fn in_order(details: &CustomerDetails, kinds: [Kind; 2]) -> Line {
    let value = |kind| match kind {
        Kind::Email => details.email(),
        Kind::Phone => details.phone(),
    };
    let parts: Vec<(Kind, &str)> = kinds
        .into_iter()
        .map(|kind| (kind, value(kind)))
        .filter(|(_, value)| !value.is_empty())
        .collect();
    Line {
        shown: parts
            .iter()
            .map(|(kind, value)| format!("{} {value}", glyph(*kind)))
            .collect::<Vec<_>>()
            .join("   "),
        spoken: parts
            .iter()
            .map(|(kind, value)| spoken(*kind, value))
            .collect::<Vec<_>>()
            .join(", "),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::customer;
    use rstest::rstest;

    #[rstest]
    #[case::email_only("de", "a@b.de", "", format!("{ENVELOPE_SIMPLE} a@b.de"), "E-Mail a@b.de")]
    #[case::phone_only("de", "", "0170 1", format!("{PHONE} 0170 1"), "Telefon 0170 1")]
    #[case::both(
        "de",
        "a@b.de",
        "0170 1",
        format!("{ENVELOPE_SIMPLE} a@b.de   {PHONE} 0170 1"),
        "E-Mail a@b.de, Telefon 0170 1"
    )]
    #[case::both_in_english(
        "en",
        "a@b.de",
        "0170 1",
        format!("{ENVELOPE_SIMPLE} a@b.de   {PHONE} 0170 1"),
        "Email a@b.de, Phone 0170 1"
    )]
    #[case::phone_only_in_english("en", "", "0170 1", format!("{PHONE} 0170 1"), "Phone 0170 1")]
    #[case::neither("de", "", "", String::new(), "")]
    #[case::a_phone_with_signs_is_kept_as_it_is(
        "de",
        "",
        "+49 (30) 12/34-5",
        format!("{PHONE} +49 (30) 12/34-5"),
        "Telefon +49 (30) 12/34-5"
    )]
    fn the_line_has_the_email_then_the_phone_with_icons_and_says_their_names(
        #[case] locale: &str,
        #[case] email: &str,
        #[case] phone: &str,
        #[case] shown: String,
        #[case] spoken: &str,
    ) {
        rust_i18n::set_locale(locale);

        let line = line(&customer(1, "Anna", email, phone).details);

        assert_eq!((line.shown.as_str(), line.spoken.as_str()), (shown.as_str(), spoken));
    }

    #[rstest]
    #[case::both("a@b.de", "0170 1", format!("{PHONE} 0170 1   {ENVELOPE_SIMPLE} a@b.de"), "Telefon 0170 1, E-Mail a@b.de")]
    #[case::email_only("a@b.de", "", format!("{ENVELOPE_SIMPLE} a@b.de"), "E-Mail a@b.de")]
    fn the_line_with_the_phone_first_has_it_before_the_email(
        #[case] email: &str,
        #[case] phone: &str,
        #[case] shown: String,
        #[case] spoken: &str,
    ) {
        rust_i18n::set_locale("de");
        let line = phone_first(&customer(1, "Anna", email, phone).details);
        assert_eq!((line.shown.as_str(), line.spoken.as_str()), (shown.as_str(), spoken));
    }

    #[test]
    fn the_kinds_have_keys_of_their_own() {
        assert_eq!((Kind::Email.key(), Kind::Phone.key()), ("email", "phone"));
    }

    #[test]
    fn each_kind_has_its_icon_and_its_name() {
        rust_i18n::set_locale("en");
        assert_eq!(
            (glyph(Kind::Email), name(Kind::Email)),
            (ENVELOPE_SIMPLE, "Email".to_owned())
        );
        assert_eq!((glyph(Kind::Phone), name(Kind::Phone)), (PHONE, "Phone".to_owned()));
        assert_eq!(spoken(Kind::Phone, "1 2"), "Phone 1 2");
    }
}
