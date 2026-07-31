//! src/models/plate_models.rs
//! Argentine license plate as a newtype: constructible only through [`Plate::parse`]. See §6.4.

use std::fmt;

use thiserror::Error;

/// License plate formats currently in use in Argentina.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlateFormat {
    /// Car registered before 2016: `AAA123`
    LegacyCar,
    /// Mercosur car: `AB123CD`
    MercosurCar,
    /// Motorcycle registered before 2016: `123ABC`
    LegacyMotorcycle,
    /// Mercosur motorcycle: `A123BCD`
    MercosurMotorcycle,
}

/// Reasons a string is not a valid plate.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PlateError {
    /// The string is empty after normalization.
    #[error("plate is empty")]
    Empty,

    /// The string holds something other than letters and digits.
    #[error("plate holds an invalid character: `{0}`")]
    InvalidCharacters(String),

    /// The shape matches no known Argentine format.
    #[error("`{0}` matches no known Argentine plate format")]
    UnknownFormat(String),
}

/// A validated, normalized plate.
/// The field is private on purpose: no `parse`, no `Plate`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Plate {
    normalized: String,
    format: PlateFormat,
}

impl Plate {
    /// Validates and normalizes a plate: uppercase, no whitespace or separators.
    /// # Errors
    /// [`PlateError`] if empty (`Empty`), holds a non-alphanumeric char (`InvalidCharacters`), or matches no format (`UnknownFormat`).
    pub fn parse(raw: &str) -> Result<Self, PlateError> {
        let normalized = normalize(raw);

        if normalized.is_empty() {
            return Err(PlateError::Empty);
        }

        // Rejected rather than guessed: a mistyped plate must fail loudly instead of
        // being silently corrected into a different valid plate.
        if let Some(invalid) = normalized.chars().find(|c| !c.is_ascii_alphanumeric()) {
            return Err(PlateError::InvalidCharacters(invalid.to_string()));
        }

        match classify(&normalized) {
            Some(format) => Ok(Self { normalized, format }),
            None => Err(PlateError::UnknownFormat(normalized)),
        }
    }

    /// Canonical form used for storage and indexing: `AB123CD`.
    #[must_use]
    pub fn normalized(&self) -> &str {
        &self.normalized
    }

    /// The detected format.
    #[must_use]
    pub fn format(&self) -> PlateFormat {
        self.format
    }

    /// Human-readable form for the UI: `AB 123 CD`.
    #[must_use]
    pub fn display(&self) -> String {
        let s = &self.normalized;
        match self.format {
            PlateFormat::LegacyCar => format!("{} {}", &s[0..3], &s[3..6]),
            PlateFormat::MercosurCar => format!("{} {} {}", &s[0..2], &s[2..5], &s[5..7]),
            PlateFormat::LegacyMotorcycle => format!("{} {}", &s[0..3], &s[3..6]),
            PlateFormat::MercosurMotorcycle => format!("{} {} {}", &s[0..1], &s[1..4], &s[4..7]),
        }
    }
}

impl fmt::Display for Plate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.display())
    }
}

/// Uppercases and strips the separators people commonly type.
/// Ambiguous characters (`O`/`0`, `I`/`1`) are NOT collapsed — open decision in §13.
fn normalize(raw: &str) -> String {
    raw.chars()
        .filter(|c| !c.is_whitespace() && *c != '-' && *c != '.')
        .flat_map(char::to_uppercase)
        .collect()
}

/// Classifies by shape (`L` letter, `D` digit), avoiding four chains of index conditionals.
fn classify(normalized: &str) -> Option<PlateFormat> {
    let shape: String = normalized
        .chars()
        .map(|c| if c.is_ascii_alphabetic() { 'L' } else { 'D' })
        .collect();

    match shape.as_str() {
        "LLLDDD" => Some(PlateFormat::LegacyCar),
        "LLDDDLL" => Some(PlateFormat::MercosurCar),
        "DDDLLL" => Some(PlateFormat::LegacyMotorcycle),
        "LDDDLLL" => Some(PlateFormat::MercosurMotorcycle),
        _ => None,
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    /// Scenario:
    /// Well-formed plates covering the four Argentine formats
    /// Expectation:
    /// Each one is accepted and classified with its format
    #[rstest]
    #[case("AAA123", PlateFormat::LegacyCar)]
    #[case("AB123CD", PlateFormat::MercosurCar)]
    #[case("123ABC", PlateFormat::LegacyMotorcycle)]
    #[case("A123BCD", PlateFormat::MercosurMotorcycle)]
    fn when_parse_with_valid_plate_should_detect_format(
        #[case] input: &str,
        #[case] expected: PlateFormat,
    ) {
        let plate = Plate::parse(input).expect("should be valid");

        assert_eq!(expected, plate.format());
        assert_eq!(input, plate.normalized());
    }

    /// Scenario:
    /// The same plate typed with lowercase, spaces and hyphens
    /// Expectation:
    /// All of them normalize to the same canonical form
    #[rstest]
    #[case("ab123cd")]
    #[case("AB 123 CD")]
    #[case("ab-123-cd")]
    #[case("  AB123CD  ")]
    fn when_parse_with_separators_or_lowercase_should_normalize(#[case] input: &str) {
        let plate = Plate::parse(input).expect("should be valid");

        assert_eq!("AB123CD", plate.normalized());
    }

    /// Scenario:
    /// Strings whose shape matches no Argentine format
    /// Expectation:
    /// Rejected with UnknownFormat
    #[rstest]
    #[case("AB12CD")] // too short
    #[case("ABC1234")] // one digit too many
    #[case("123456")] // no letters
    #[case("ABCDEFG")] // no digits
    fn when_parse_with_unknown_shape_should_fail(#[case] input: &str) {
        let result = Plate::parse(input);

        assert!(matches!(result, Err(PlateError::UnknownFormat(_))));
    }

    /// Scenario:
    /// Empty input, or input left empty once separators are stripped
    /// Expectation:
    /// Rejected with Empty
    #[rstest]
    #[case("")]
    #[case("   ")]
    #[case("---")]
    fn when_parse_with_blank_input_should_fail_as_empty(#[case] input: &str) {
        assert_eq!(Err(PlateError::Empty), Plate::parse(input));
    }

    /// Scenario:
    /// Plate holding a character that is neither a letter nor a digit
    /// Expectation:
    /// Rejected without attempting to correct it
    #[test]
    fn when_parse_with_invalid_character_should_reject_without_correcting() {
        let result = Plate::parse("AB1$3CD");

        assert!(matches!(result, Err(PlateError::InvalidCharacters(_))));
    }

    /// Scenario:
    /// Valid plates of each format rendered for display
    /// Expectation:
    /// Grouped with spaces according to the detected format
    #[rstest]
    #[case("AAA123", "AAA 123")]
    #[case("AB123CD", "AB 123 CD")]
    #[case("123ABC", "123 ABC")]
    #[case("A123BCD", "A 123 BCD")]
    fn when_display_with_valid_plate_should_group_by_format(
        #[case] input: &str,
        #[case] expected: &str,
    ) {
        let plate = Plate::parse(input).expect("should be valid");

        assert_eq!(expected, plate.display());
    }

    /// Scenario:
    /// Two different spellings of the same plate
    /// Expectation:
    /// They compare equal, so the type works as a lookup key
    #[test]
    fn when_comparing_with_different_spellings_should_be_equal() {
        let a = Plate::parse("ab 123 cd").expect("valid");
        let b = Plate::parse("AB-123-CD").expect("valid");

        assert_eq!(a, b);
    }
}

// End of File
