use std::fmt;

#[derive(Debug, Clone)]
pub enum Error {
    /// Network / HTTP level failure.
    Transport(String),
    /// The response did not look like what we expect.
    Parse(String),
    /// YouTube refused to play the video.
    Player(String),
    /// The URL did not contain anything we can extract.
    Unsupported(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Transport(m) => write!(f, "network error: {m}"),
            Error::Parse(m) => write!(f, "parse error: {m}"),
            Error::Player(m) => write!(f, "player error: {m}"),
            Error::Unsupported(m) => write!(f, "unsupported: {m}"),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error::Parse(e.to_string())
    }
}
