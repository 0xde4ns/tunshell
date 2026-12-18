use crate::db::{Participant, Session, SessionStore};
use log::*;
use serde::{Deserialize, Serialize};
use warp::{Rejection, Reply, http::Response};

#[derive(Serialize, Deserialize, Debug)]
struct ResponsePayload<'a> {
    peer1_key: &'a str,
    peer2_key: &'a str,
}

pub(crate) async fn create_session(mut store: SessionStore) -> Result<Box<dyn Reply>, Rejection> {
    debug!("creating new session");
    let session = Session::new(Participant::default(), Participant::default());

    let result = store.save(&session).await;

    if let Err(err) = result {
        error!("error while saving session: {}", err);

        return Ok(Box::new(
            Response::builder()
                .status(500)
                .body("error occurred while saving session")
                .unwrap(),
        ));
    }

    Ok(Box::new(warp::reply::json(&ResponsePayload {
        peer1_key: &session.peer1.key,
        peer2_key: &session.peer2.key,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use http_body_util::BodyExt;
    use serde_json;
    use tokio::runtime::Runtime;

    #[test]
    fn test_create_session() {
        Runtime::new().unwrap().block_on(async {
            let store = SessionStore::new(db::connect().await.unwrap());

            let session = create_session(store).await.unwrap();

            let body = session
                .into_response()
                .into_body()
                .collect()
                .await
                .unwrap()
                .to_bytes();

            let response = serde_json::from_slice::<ResponsePayload<'_>>(body.as_ref()).unwrap();

            assert_ne!(response.peer1_key, "");
            assert_ne!(response.peer2_key, "");

            debug!("response: {:?}", response);
        });
    }
}
