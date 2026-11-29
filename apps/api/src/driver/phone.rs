//! Nigerian mobile numbers, normalised to E.164 (`+234` and 10 digits).

/// Normalises a Nigerian mobile number as people type it: `0803 123 4567`, `803-123-4567`,
/// `+234 803 123 4567`, `2348031234567`, `+234 (0)803…`. Spaces, dashes, dots and brackets
/// are ignored. The 10-digit national number must start with 7, 8 or 9 (mobile ranges).
/// `None` for anything else.
pub fn normalise(input: &str) -> Option<String> {
    let input = input.trim();
    if input.len() > 32 {
        return None;
    }
    let (plus, rest) = match input.strip_prefix('+') {
        Some(rest) => (true, rest),
        None => (false, input),
    };
    let mut digits = String::with_capacity(16);
    for c in rest.chars() {
        match c {
            '0'..='9' => digits.push(c),
            ' ' | '-' | '.' | '(' | ')' => {}
            _ => return None,
        }
    }
    let national = if let Some(n) = digits.strip_prefix("234") {
        // "+234 0803…": the trunk 0 written after the country code.
        n.strip_prefix('0').filter(|n| n.len() == 10).unwrap_or(n)
    } else if plus {
        // Another country code.
        return None;
    } else if let Some(n) = digits.strip_prefix('0') {
        n
    } else {
        &digits
    };
    let valid = national.len() == 10 && matches!(national.as_bytes()[0], b'7' | b'8' | b'9');
    valid.then(|| format!("+234{national}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_ways_of_writing_a_number_normalise_to_e164() {
        for input in [
            "08031234567",
            "0803 123 4567",
            "803-123-4567",
            "8031234567",
            "+2348031234567",
            "+234 803 123 4567",
            "2348031234567",
            "+234 (0) 803 123 4567",
            "+23408031234567",
            "  0803.123.4567 ",
        ] {
            assert_eq!(
                normalise(input).as_deref(),
                Some("+2348031234567"),
                "{input}"
            );
        }
        assert_eq!(normalise("07012345678").as_deref(), Some("+2347012345678"));
        assert_eq!(normalise("09012345678").as_deref(), Some("+2349012345678"));
    }

    #[test]
    fn other_numbers_are_refused() {
        for input in [
            "",
            "0803123456",       // too short
            "080312345678",     // too long
            "01 234 5678",      // landline
            "06031234567",      // not a mobile range
            "+447911123456",    // another country
            "+1 803 123 4567",  // another country
            "0803123456a",      // letters
            "+234803123456789", // too long
            "++2348031234567",
            "0803 123 4567 ext 2",
        ] {
            assert_eq!(normalise(input), None, "{input}");
        }
    }
}
