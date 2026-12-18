use crate::db::Session;
use time::{Duration, OffsetDateTime};

pub(super) fn is_session_valid_to_join(session: &Session, key: &str) -> bool {
    // Ensure session is not older than a day
    if OffsetDateTime::now_utc() - session.created_at > Duration::days(1) {
        return false;
    }

    let participant = session.participant(key);

    if participant.is_none() {
        return false;
    }

    return true;
}
