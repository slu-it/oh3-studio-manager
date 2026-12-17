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

/// Whether a record with these `fields` and `phones` matches what the user typed into a search field: every word of
/// `query` (split at whitespace) must be found, in some field, folded as [`sort_key()`] folds (case, accents and ß do not
/// count), or in a phone number. There only digits
/// compare, however either is grouped: a word that looks like (a part of) a phone number, only ASCII digits and
/// `+ - / ( )`, is found where a phone's digits contain its digits. A whole run of such words side by side is found too where
/// they contain the digits of all of it joined ("+49 170 11"); parts of the run are not joined. Fewer than three digits are
/// found in no phone. A blank query matches everything.
pub fn matches(query: &str, fields: &[&str], phones: &[&str]) -> bool {
    let fields: Vec<String> = fields.iter().map(|field| sort_key(field)).collect();
    let phones: Vec<String> = phones.iter().map(|phone| digits(phone)).collect();
    let in_some_field = |word: &str| fields.iter().any(|field| field.contains(word));
    let in_some_phone = |number: &str| {
        let wanted = digits(number);
        wanted.len() >= MIN_PHONE_QUERY_DIGITS && phones.iter().any(|phone| phone.contains(&wanted))
    };
    let like_phone = |word: &str| word.chars().all(is_phone_char);
    let query = sort_key(query);
    let words: Vec<&str> = query.split_whitespace().collect();
    // A run of words that look like numbers is either one number written with spaces, all of it joined, or each word counts
    // on its own.
    words.chunk_by(|a, b| like_phone(a) && like_phone(b)).all(|group| {
        let number = |text: &str| like_phone(text) && in_some_phone(text);
        number(&group.concat()) || group.iter().all(|word| in_some_field(word) || number(word))
    })
}

/// The text to sort and to search `text` by: lower case, the accented letters of the Latin alphabets of Europe (ä é ç ñ ø
/// ł ş š å …) as their base letter, ß as "ss", æ as "ae" and œ as "oe", so "Ärzte" stands between "Arzt" and "Auto" and
/// "sahin" finds "Şahin". A letter followed by combining marks (U+0300 to U+036F: "a" and "\u{308}", as macOS writes
/// names of files) counts as the letter alone, so both ways of writing "ä" are alike. Letters of other scripts, other
/// blocks of combining marks (rare in names) and letters without a base letter (þ ð) stay as they are.
pub fn sort_key(text: &str) -> String {
    let mut key = String::with_capacity(text.len());
    for c in text.to_lowercase().chars() {
        match c {
            '\u{300}'..='\u{36F}' => {}
            'ß' => key.push_str("ss"),
            'æ' => key.push_str("ae"),
            'œ' => key.push_str("oe"),
            other => key.push(base_letter(other)),
        }
    }
    key
}

/// The base letter of the lower-case letter `c`, or `c` itself.
fn base_letter(c: char) -> char {
    match c {
        'ä' | 'á' | 'à' | 'â' | 'ã' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'č' | 'ĉ' | 'ċ' => 'c',
        'ď' | 'đ' => 'd',
        'é' | 'è' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => 'e',
        'ğ' | 'ĝ' | 'ġ' | 'ģ' => 'g',
        'í' | 'ì' | 'î' | 'ï' | 'ī' | 'ĭ' | 'į' | 'ı' => 'i',
        'ł' | 'ľ' | 'ĺ' | 'ļ' => 'l',
        'ñ' | 'ń' | 'ň' | 'ņ' => 'n',
        'ö' | 'ó' | 'ò' | 'ô' | 'õ' | 'ø' | 'ō' | 'ŏ' | 'ő' => 'o',
        'ř' | 'ŕ' => 'r',
        'ś' | 'š' | 'ş' | 'ŝ' | 'ș' => 's',
        'ť' | 'ţ' | 'ț' => 't',
        'ü' | 'ú' | 'ù' | 'û' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => 'u',
        'ý' | 'ÿ' | 'ŷ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        other => other,
    }
}

#[cfg(test)]
mod tests;
