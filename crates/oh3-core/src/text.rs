//! Text the user types: the cleaning and checks the models share, and how lists search and sort by text.

/// Why a field's text is not valid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldError {
    /// More than `max` characters after cleaning.
    TooLong { max: usize },
    /// A character other than digits, space, `+`, `-`, `/`, `(` and `)`.
    InvalidPhone,
    /// Not of the form `name@domain.tld`, or whitespace in it.
    InvalidEmail,
    /// Not a whole number from 1 to 999.
    InvalidPeople,
}

pub(crate) const MAX_TITLE_CHARS: usize = 100;
pub(crate) const MAX_NOTE_CHARS: usize = 2000;
const MAX_PHONE_CHARS: usize = 40;
const MAX_EMAIL_CHARS: usize = 200;
const MAX_PEOPLE: u16 = 999;
/// The fewest digits a search text needs to be compared with phone numbers: two would match nearly every number.
const MIN_PHONE_QUERY_DIGITS: usize = 3;

/// `input` on one line: every control character (NUL, tab, newline, …) replaced with a space, then trimmed.
pub(crate) fn single_line(input: &str) -> String {
    let spaced: String = input.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    spaced.trim().to_owned()
}

/// The note with its line breaks as LF, every other control character a space, trimmed.
pub(crate) fn note_text(input: &str) -> String {
    let lines = input.replace("\r\n", "\n").replace('\r', "\n");
    let spaced: String = lines
        .chars()
        .map(|c| if c.is_control() && c != '\n' { ' ' } else { c })
        .collect();
    spaced.trim().to_owned()
}

/// [`FieldError::TooLong`] if `text` has more than `max` characters.
pub(crate) fn too_long(text: &str, max: usize) -> Option<FieldError> {
    (text.chars().count() > max).then_some(FieldError::TooLong { max })
}

/// What is wrong with `phone` (one line): over 40 characters, or one other than ASCII digits, space and `+ - / ( )`.
/// An empty one is valid.
pub(crate) fn phone_error(phone: &str) -> Option<FieldError> {
    if let Some(error) = too_long(phone, MAX_PHONE_CHARS) {
        return Some(error);
    }
    let valid = phone.chars().all(is_phone_char);
    (!valid).then_some(FieldError::InvalidPhone)
}

/// What is wrong with `email` (one line): over 200 characters, or not of the form `name@domain.tld`. An empty one is
/// valid.
pub(crate) fn email_error(email: &str) -> Option<FieldError> {
    if let Some(error) = too_long(email, MAX_EMAIL_CHARS) {
        return Some(error);
    }
    (!email.is_empty() && !is_email(email)).then_some(FieldError::InvalidEmail)
}

/// Whether `email` is `name@domain` with a dot in the domain that is neither its first nor its last character, and
/// no whitespace anywhere.
fn is_email(email: &str) -> bool {
    if email.chars().any(char::is_whitespace) {
        return false;
    }
    let Some((name, domain)) = email.split_once('@') else {
        return false;
    };
    let mut inner = domain.chars();
    inner.next();
    inner.next_back();
    !name.is_empty() && !domain.contains('@') && inner.as_str().contains('.')
}

/// The number of people in `text` (trimmed): none for an empty text, else ASCII digits from 1 to 999.
pub(crate) fn people_count(text: &str) -> Result<Option<u16>, FieldError> {
    if text.is_empty() {
        return Ok(None);
    }
    if !text.chars().all(|c| c.is_ascii_digit()) {
        return Err(FieldError::InvalidPeople);
    }
    // All digits: parsing fails only on overflow, which is over 999 anyway.
    match text.parse::<u16>() {
        Ok(n) if (1..=MAX_PEOPLE).contains(&n) => Ok(Some(n)),
        _ => Err(FieldError::InvalidPeople),
    }
}

/// Whether `c` may stand in a phone number: an ASCII digit, a space or one of `+ - / ( )`.
fn is_phone_char(c: char) -> bool {
    c.is_ascii_digit() || " +-/()".contains(c)
}

/// The ASCII digits of `phone`, without everything between them.
pub(crate) fn digits(phone: &str) -> String {
    phone.chars().filter(char::is_ascii_digit).collect()
}

/// Whether a record with these `fields` and `phones` matches what the user typed into a search field. Every word of
/// `query` (split at whitespace) must be contained in some field, ignoring case. A query that looks like a phone number
/// (at least three ASCII digits, otherwise only spaces and `+ - / ( )`) also matches a phone whose digits contain the
/// query's digits, however either is grouped. A blank query matches everything.
pub fn matches(query: &str, fields: &[&str], phones: &[&str]) -> bool {
    let fields: Vec<String> = fields.iter().map(|field| field.to_lowercase()).collect();
    let in_some_field = |word: &str| fields.iter().any(|field| field.contains(word));
    if query.to_lowercase().split_whitespace().all(in_some_field) {
        return true;
    }
    let wanted = digits(query);
    wanted.len() >= MIN_PHONE_QUERY_DIGITS
        && query.chars().all(is_phone_char)
        && phones.iter().any(|phone| digits(phone).contains(&wanted))
}

/// The text to sort `text` by: lower case, common accented letters (ä é ç ñ …) as their base letter and ß as "ss", so
/// "Ärzte" stands between "Arzt" and "Auto".
pub fn sort_key(text: &str) -> String {
    let mut key = String::with_capacity(text.len());
    for c in text.to_lowercase().chars() {
        match c {
            'ä' | 'á' | 'à' | 'â' => key.push('a'),
            'é' | 'è' | 'ê' => key.push('e'),
            'í' | 'ì' | 'î' => key.push('i'),
            'ö' | 'ó' | 'ò' | 'ô' => key.push('o'),
            'ü' | 'ú' | 'ù' | 'û' => key.push('u'),
            'ç' => key.push('c'),
            'ñ' => key.push('n'),
            'ß' => key.push_str("ss"),
            other => key.push(other),
        }
    }
    key
}

#[cfg(test)]
mod tests;
