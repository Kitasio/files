use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NostrEvent {
    pub id: String,
    pub pubkey: String,
    pub created_at: i64,
    pub kind: u16,
    pub tags: Vec<Vec<String>>,
    pub content: String,
    pub sig: String,
}

impl NostrEvent {
    pub fn is_valid_kind_24242(&self) -> bool {
        self.kind == 24242
    }

    pub fn is_created_in_past(&self, now: i64) -> bool {
        self.created_at <= now
    }

    pub fn get_expiration(&self) -> Option<i64> {
        self.tags
            .iter()
            .find(|tag| tag.len() >= 2 && tag[0] == "expiration")
            .and_then(|tag| tag[1].parse::<i64>().ok())
    }

    pub fn is_not_expired(&self, now: i64) -> bool {
        self.get_expiration()
            .map(|exp| exp > now)
            .unwrap_or(false)
    }

    pub fn get_t_tag(&self) -> Option<String> {
        self.tags
            .iter()
            .find(|tag| tag.len() >= 2 && tag[0] == "t")
            .map(|tag| tag[1].clone())
    }

    pub fn get_x_tags(&self) -> Vec<String> {
        self.tags
            .iter()
            .filter(|tag| tag.len() >= 2 && tag[0] == "x")
            .map(|tag| tag[1].clone())
            .collect()
    }

    pub fn get_server_tag(&self) -> Option<String> {
        self.tags
            .iter()
            .find(|tag| tag.len() >= 2 && tag[0] == "server")
            .map(|tag| tag[1].clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_event() -> NostrEvent {
        NostrEvent {
            id: "bb653c815da18c089f3124b41c4b5ec072a40b87ca0f50bbbc6ecde9aca442eb".to_string(),
            pubkey: "b53185b9f27962ebdf76b8a9b0a84cd8b27f9f3d4abd59f715788a3bf9e7f75e".to_string(),
            kind: 24242,
            content: "Upload bitcoin.pdf".to_string(),
            created_at: 1708773959,
            tags: vec![
                vec!["t".to_string(), "upload".to_string()],
                vec!["x".to_string(), "b1674191a88ec5cdd733e4240a81803105dc412d6c6708d53ab94fc248f4f553".to_string()],
                vec!["expiration".to_string(), "1708858680".to_string()],
            ],
            sig: "d0d58c92afb3f4f1925120b99c39cffe77d93e82f488c5f8f482e8f97df75c53".to_string(),
        }
    }

    #[test]
    fn test_is_valid_kind_24242() {
        let event = create_test_event();
        assert!(event.is_valid_kind_24242());

        let mut invalid_event = event.clone();
        invalid_event.kind = 1;
        assert!(!invalid_event.is_valid_kind_24242());
    }

    #[test]
    fn test_is_created_in_past() {
        let event = create_test_event();
        let now = 1708773960;
        assert!(event.is_created_in_past(now));

        let past = 1708773958;
        assert!(!event.is_created_in_past(past));
    }

    #[test]
    fn test_get_expiration() {
        let event = create_test_event();
        assert_eq!(event.get_expiration(), Some(1708858680));

        let mut no_exp_event = event.clone();
        no_exp_event.tags = vec![vec!["t".to_string(), "upload".to_string()]];
        assert_eq!(no_exp_event.get_expiration(), None);
    }

    #[test]
    fn test_is_not_expired() {
        let event = create_test_event();
        let now = 1708858679;
        assert!(event.is_not_expired(now));

        let future = 1708858681;
        assert!(!event.is_not_expired(future));
    }

    #[test]
    fn test_get_t_tag() {
        let event = create_test_event();
        assert_eq!(event.get_t_tag(), Some("upload".to_string()));

        let mut no_t_event = event.clone();
        no_t_event.tags = vec![vec!["x".to_string(), "hash".to_string()]];
        assert_eq!(no_t_event.get_t_tag(), None);
    }

    #[test]
    fn test_get_x_tags() {
        let event = create_test_event();
        let x_tags = event.get_x_tags();
        assert_eq!(x_tags.len(), 1);
        assert_eq!(x_tags[0], "b1674191a88ec5cdd733e4240a81803105dc412d6c6708d53ab94fc248f4f553");

        let mut multi_x_event = event.clone();
        multi_x_event.tags.push(vec!["x".to_string(), "another_hash".to_string()]);
        let x_tags = multi_x_event.get_x_tags();
        assert_eq!(x_tags.len(), 2);
    }

    #[test]
    fn test_get_server_tag() {
        let mut event = create_test_event();
        event.tags.push(vec!["server".to_string(), "https://cdn.example.com/".to_string()]);
        assert_eq!(event.get_server_tag(), Some("https://cdn.example.com/".to_string()));
    }
}
