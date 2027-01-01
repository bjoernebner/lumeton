//! What lets a device in the network in: a code the user types there, and the token its browser
//! gets for it. The code is short enough to try them all, so it is never kept outside this computer
//! and every try is slowed down; the token is too long to guess.

use serde::{Deserialize, Serialize};
use std::fmt;
use ts_rs::TS;

/// Made each time remote access is switched on, and gone when it is switched off.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemoteKey {
    code: RemoteCode,
    token: RemoteToken,
}

impl RemoteKey {
    /// Fails when the system gives no random numbers.
    pub(crate) fn random() -> Result<Self, getrandom::Error> {
        let code = loop {
            if let Some(code) = RemoteCode::evenly_from(getrandom::u32()?) {
                break code;
            }
        };
        let mut bytes = [0; RemoteToken::BYTES];
        getrandom::fill(&mut bytes)?;
        let token = RemoteToken(bytes.iter().map(|byte| format!("{byte:02x}")).collect());
        Ok(Self { code, token })
    }

    pub fn code(&self) -> RemoteCode {
        self.code
    }

    pub fn token(&self) -> &RemoteToken {
        &self.token
    }
}

/// Six digits, 000000 to 999999.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(try_from = "String", into = "String")]
#[ts(type = "string")]
pub struct RemoteCode(u32);

// The messages leave out the text, because they end in the log.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("The code for remote access is not six digits.")]
pub struct InvalidRemoteCode;

impl RemoteCode {
    pub const DIGITS: usize = 6;
    const COUNT: u32 = 1_000_000;

    /// `None` for the numbers above the last full million, which would make some codes likelier.
    fn evenly_from(random: u32) -> Option<Self> {
        let full_millions = u32::MAX - u32::MAX % Self::COUNT;
        (random < full_millions).then_some(Self(random % Self::COUNT))
    }

    /// `None` unless the text is exactly the six digits.
    pub fn parse(text: &str) -> Option<Self> {
        let six_digits = text.len() == Self::DIGITS && text.bytes().all(|b| b.is_ascii_digit());
        if !six_digits {
            return None;
        }
        text.parse().ok().map(Self)
    }
}

impl TryFrom<String> for RemoteCode {
    type Error = InvalidRemoteCode;

    fn try_from(text: String) -> Result<Self, InvalidRemoteCode> {
        Self::parse(&text).ok_or(InvalidRemoteCode)
    }
}

impl From<RemoteCode> for String {
    fn from(code: RemoteCode) -> Self {
        format!("{:06}", code.0)
    }
}

impl fmt::Debug for RemoteCode {
    /// Keeps the code out of every log.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("RemoteCode")
    }
}

/// 256 random bits as hex digits. It goes into the prefs file and the cookie of a browser that knew
/// the code, never into a message to a client.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String")]
pub struct RemoteToken(String);

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("The token for remote access is not {} hex digits.", 2 * RemoteToken::BYTES)]
pub struct InvalidRemoteToken;

impl RemoteToken {
    const BYTES: usize = 32;

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Takes as long for a nearly right text as for a wrong one, so the time tells nothing.
    pub fn matches(&self, text: &str) -> bool {
        let differences = (self.0.bytes().zip(text.bytes()))
            .fold(0, |differences, (ours, theirs)| {
                differences | (ours ^ theirs)
            });
        text.len() == self.0.len() && differences == 0
    }
}

impl TryFrom<String> for RemoteToken {
    type Error = InvalidRemoteToken;

    fn try_from(text: String) -> Result<Self, InvalidRemoteToken> {
        let is_token =
            text.len() == 2 * Self::BYTES && text.bytes().all(|byte| byte.is_ascii_hexdigit());
        is_token.then_some(Self(text)).ok_or(InvalidRemoteToken)
    }
}

impl fmt::Debug for RemoteToken {
    /// Keeps the token out of every log.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("RemoteToken")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_keeps_its_leading_zeros_and_every_code_is_equally_likely() {
        let code = |random: u32| RemoteCode::evenly_from(random).map(String::from);
        assert_eq!(code(42), Some("000042".into()));
        assert_eq!(code(4_293_999_999), Some("999999".into()));
        assert_eq!(code(4_294_000_000), None);
        assert_eq!(RemoteCode::parse("000042"), Some(RemoteCode(42)));
        for text in ["42", "+00042", "0000042", "00 042", "00004٢"] {
            assert_eq!(RemoteCode::parse(text), None, "{text}");
        }
    }

    #[test]
    fn only_the_whole_token_matches() {
        let token = RemoteKey::random().unwrap().token;
        let text = token.as_str().to_string();
        assert!(token.matches(&text));
        let mut last_differs = text.clone();
        last_differs.pop();
        assert!(!token.matches(&last_differs));
        last_differs.push('x');
        assert!(!token.matches(&last_differs));
        assert!(!token.matches(""));
        assert!(!token.matches(&format!("{text}0")));
    }
}
