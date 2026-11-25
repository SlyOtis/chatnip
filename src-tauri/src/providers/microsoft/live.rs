use super::MicrosoftProvider;
use crate::providers::models::ProviderAuth;
use crate::providers::traits::{ConversationType, LiveEvent, LiveSink, ProviderTrait, RemoteChange, ResponseConversation};
use azure_core::credentials::{AccessToken, Secret, TokenCredential, TokenRequestOptions};
use azure_core::error::ErrorKind;
use azure_core::time::OffsetDateTime;
use azure_messaging_eventhubs::{ConsumerClient, OpenReceiverOptions, StartLocation, StartPosition};
use chrono::{DateTime, Duration, Utc};
use futures::StreamExt;
use reqwest::Client;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

const HUB_SCOPE: &str = "https://eventhubs.azure.net/user_impersonation";
const HUB_PERMISSION: &str = "Event Hubs live updates need the Azure Event Hubs delegated permission user_impersonation granted to the app registration";
const HUB_PREFIX: &str = "EventHub:";
const STATE_CURSOR: &str = "graph:hub:state";
const TICK_SECONDS: u64 = 60;
const TOKEN_MARGIN_MINUTES: i64 = 5;
const CLOSED: &str = "Live updates were closed";

#[derive(Debug, Clone, Copy, PartialEq)]
enum Topic {
    Chats,
    Mail,
    Presence,
}

impl Topic {
    const ALL: [Topic; 3] = [Topic::Chats, Topic::Mail, Topic::Presence];

    fn name(self) -> &'static str {
        match self {
            Topic::Chats => "chats",
            Topic::Mail => "mail",
            Topic::Presence => "presence",
        }
    }

    fn cursor(self) -> String {
        format!("graph:sub:{}", self.name())
    }

    fn lifetime(self) -> i64 {
        match self {
            Topic::Chats => 71 * 3600,
            Topic::Mail => 6 * 86400,
            Topic::Presence => 59 * 60,
        }
    }

    fn change_type(self) -> &'static str {
        match self {
            Topic::Presence => "updated",
            _ => "created,updated,deleted",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Notice {
    Chat { conversation: String, message: String, deleted: bool },
    Mail { id: String, created: bool, deleted: bool },
    Presence { user: String },
    Reauthorize { subscription: String },
    Removed { subscription: String },
    Missed,
}

#[derive(Debug)]
struct HubCredential {
    client: Client,
    tenant: String,
    client_id: String,
    client_secret: Secret,
    refresh_token: Secret,
}

#[async_trait::async_trait]
impl TokenCredential for HubCredential {
    async fn get_token(&self, _scopes: &[&str], _options: Option<TokenRequestOptions<'_>>) -> azure_core::Result<AccessToken> {
        let mut params = vec![
            ("client_id", self.client_id.as_str()),
            ("refresh_token", self.refresh_token.secret()),
            ("grant_type", "refresh_token"),
            ("scope", HUB_SCOPE),
        ];
        if !self.client_secret.secret().is_empty() {
            params.push(("client_secret", self.client_secret.secret()));
        }
        let auth = MicrosoftProvider::token_call(&self.client, &self.tenant, &params, None).await.map_err(|e| azure_core::Error::with_message(ErrorKind::Credential, e))?;
        let expires_on = OffsetDateTime::from_unix_timestamp(auth.expires_at.timestamp()).map_err(|e| azure_core::Error::with_message(ErrorKind::Credential, e.to_string()))?;
        Ok(AccessToken::new(Secret::new(auth.access_token), expires_on))
    }
}

fn parse_hub(value: &str) -> Result<(String, String), String> {
    let address = value.trim().strip_prefix(HUB_PREFIX).ok_or_else(|| format!("The event hub address has to start with {}", HUB_PREFIX))?;
    let url = url::Url::parse(address).map_err(|e| format!("The event hub address is not a URL: {}", e))?;
    let host = url.host_str().ok_or_else(|| "The event hub address has no host".to_string())?.to_string();
    let segments: Vec<&str> = url.path_segments().map(|s| s.filter(|p| !p.is_empty()).collect()).unwrap_or_default();
    match segments.as_slice() {
        [marker, name] if marker.eq_ignore_ascii_case("eventhubname") => Ok((host, name.to_string())),
        _ => Err("The event hub address has to look like EventHub:https://<namespace>.servicebus.windows.net/eventhubname/<hub>?tenantId=<domain>".to_string()),
    }
}

fn topic_of(resource: &str) -> Option<Topic> {
    let resource = resource.to_lowercase();
    if resource.contains("chats") {
        Some(Topic::Chats)
    } else if resource.contains("presences") {
        Some(Topic::Presence)
    } else if resource.contains("messages") {
        Some(Topic::Mail)
    } else {
        None
    }
}

fn quoted(resource: &str) -> Vec<String> {
    let mut found: Vec<String> = resource.split('\'').skip(1).step_by(2).map(String::from).collect();
    found.sort();
    found
}

fn parse_subscription(stored: &str) -> Option<(String, DateTime<Utc>, i64)> {
    let mut parts = stored.splitn(3, '|');
    let id = parts.next().filter(|id| !id.is_empty())?.to_string();
    let expiry = DateTime::parse_from_rfc3339(parts.next()?).ok()?.with_timezone(&Utc);
    let lifetime = parts.next()?.parse().ok()?;
    Some((id, expiry, lifetime))
}

fn due(stored: &str, now: DateTime<Utc>) -> bool {
    match parse_subscription(stored) {
        Some((_, expiry, lifetime)) => now >= expiry - Duration::seconds(lifetime / 2),
        None => true,
    }
}

fn notices(body: &Value, state: &str) -> Vec<Notice> {
    body["value"].as_array().map(|items| items.iter().filter_map(|item| notice(item, state)).collect()).unwrap_or_default()
}

fn notice(item: &Value, state: &str) -> Option<Notice> {
    if item["changeType"].as_str().is_some_and(|c| c.starts_with("Validation")) || item["clientState"].as_str() != Some(state) {
        return None;
    }
    if let Some(event) = item["lifecycleEvent"].as_str() {
        return match event {
            "reauthorizationRequired" => Some(Notice::Reauthorize { subscription: item["subscriptionId"].as_str()?.to_string() }),
            "subscriptionRemoved" => Some(Notice::Removed { subscription: item["subscriptionId"].as_str()?.to_string() }),
            "missed" => Some(Notice::Missed),
            _ => None,
        };
    }
    let resource = item["resource"].as_str()?;
    let change = item["changeType"].as_str().unwrap_or("");
    match topic_of(resource)? {
        Topic::Chats => Some(Notice::Chat {
            conversation: resource.split("chats('").nth(1)?.split('\'').next()?.to_string(),
            message: resource.split("messages('").nth(1)?.split('\'').next()?.to_string(),
            deleted: change == "deleted",
        }),
        Topic::Mail => Some(Notice::Mail { id: item["resourceData"]["id"].as_str()?.to_string(), created: change == "created", deleted: change == "deleted" }),
        Topic::Presence => Some(Notice::Presence { user: item["resourceData"]["id"].as_str()?.to_string() }),
    }
}

fn resync() -> LiveEvent {
    LiveEvent::Conversation {
        conversation: ResponseConversation { external_id: String::new(), name: String::new(), conversation_type: ConversationType::Unknown, members: Vec::new(), last_activity: Utc::now(), metadata: HashMap::new() },
    }
}

fn partition_cursor(partition: &str) -> String {
    format!("graph:hub:{}", partition)
}

fn is_gone(error: &str) -> bool {
    error.starts_with("Graph 404")
}

struct Session<'a> {
    provider: &'a MicrosoftProvider,
    auth: &'a ProviderAuth,
    sink: &'a LiveSink,
    state: String,
    me: String,
    cursors: HashMap<String, String>,
}

impl Session<'_> {
    async fn send(&self, event: LiveEvent) -> Result<(), String> {
        self.sink.send(event).await.map_err(|_| CLOSED.to_string())
    }

    async fn put_cursor(&mut self, key: String, value: String) -> Result<(), String> {
        self.cursors.insert(key.clone(), value.clone());
        self.send(LiveEvent::Cursors { cursors: HashMap::from([(key, value)]) }).await
    }

    fn base(&self, topic: Topic) -> String {
        match (topic, self.provider.api.strip_suffix("/v1.0")) {
            (Topic::Chats, Some(root)) => format!("{}/beta", root),
            _ => self.provider.api.clone(),
        }
    }

    fn resource(&self, topic: Topic) -> Option<String> {
        match topic {
            Topic::Chats => Some(format!("/users/{}/chats/getAllMessages", self.me)),
            Topic::Mail => Some("/me/messages".to_string()),
            Topic::Presence => {
                let ids: Vec<String> = self.provider.presence_ids.iter().filter(|id| !id.contains('@')).take(650).map(|id| format!("'{}'", id)).collect();
                if ids.is_empty() {
                    None
                } else {
                    Some(format!("/communications/presences?$filter=id in ({})", ids.join(",")))
                }
            }
        }
    }

    fn stored(&self, topic: Topic) -> Option<&String> {
        self.cursors.get(&topic.cursor())
    }

    async fn record(&mut self, topic: Topic, id: &str, response: &Value, requested: DateTime<Utc>) -> Result<(), String> {
        let expiry = response["expirationDateTime"].as_str().and_then(|e| DateTime::parse_from_rfc3339(e).ok()).map(|e| e.with_timezone(&Utc)).unwrap_or(requested);
        let lifetime = (expiry - Utc::now()).num_seconds().max(1);
        self.put_cursor(topic.cursor(), format!("{}|{}|{}", id, expiry.to_rfc3339(), lifetime)).await
    }

    async fn create(&mut self, topic: Topic) -> Result<(), String> {
        let Some(resource) = self.resource(topic) else { return Ok(()) };
        let base = self.base(topic);
        let requested = Utc::now() + Duration::seconds(topic.lifetime());
        let hub = &self.provider.event_hub;
        let body = json!({
            "changeType": topic.change_type(),
            "notificationUrl": hub,
            "lifecycleNotificationUrl": hub,
            "resource": resource,
            "expirationDateTime": requested.to_rfc3339(),
            "clientState": self.state,
        });
        match self.provider.post_json(self.auth, &format!("{}/subscriptions", base), &body).await {
            Ok(created) => {
                let id = created["id"].as_str().ok_or_else(|| "Graph created a subscription without an id".to_string())?.to_string();
                self.record(topic, &id, &created, requested).await
            }
            Err(e) if e.starts_with("Graph 409") => {
                let listed = self.provider.get_json(self.auth, &format!("{}/subscriptions", base)).await?;
                let own = listed["value"]
                    .as_array()
                    .and_then(|items| items.iter().find(|s| s["clientState"].as_str() == Some(self.state.as_str()) && s["resource"].as_str().and_then(topic_of) == Some(topic)))
                    .and_then(|s| s["id"].as_str())
                    .map(String::from)
                    .ok_or(e.clone())?;
                if self.renew(topic, &own).await? {
                    Ok(())
                } else {
                    Err(e)
                }
            }
            Err(e) => Err(e),
        }
    }

    async fn renew(&mut self, topic: Topic, id: &str) -> Result<bool, String> {
        let requested = Utc::now() + Duration::seconds(topic.lifetime());
        let url = format!("{}/subscriptions/{}", self.base(topic), id);
        match self.provider.patch_json(self.auth, &url, &json!({ "expirationDateTime": requested.to_rfc3339() })).await {
            Ok(renewed) => {
                self.record(topic, id, &renewed, requested).await?;
                Ok(true)
            }
            Err(e) if is_gone(&e) => Ok(false),
            Err(e) => Err(e),
        }
    }

    async fn ensure(&mut self, topic: Topic) -> Result<(), String> {
        let Some(resource) = self.resource(topic) else { return Ok(()) };
        let Some(stored) = self.stored(topic).cloned() else { return self.create(topic).await };
        let Some((id, _, _)) = parse_subscription(&stored) else { return self.create(topic).await };
        let url = format!("{}/subscriptions/{}", self.base(topic), id);
        match self.provider.get_json(self.auth, &url).await {
            Ok(current) => {
                if topic == Topic::Presence && quoted(current["resource"].as_str().unwrap_or("")) != quoted(&resource) {
                    self.provider.delete(self.auth, &url).await?;
                    return self.create(topic).await;
                }
                if due(&stored, Utc::now()) && !self.renew(topic, &id).await? {
                    return self.create(topic).await;
                }
                Ok(())
            }
            Err(e) if is_gone(&e) => self.create(topic).await,
            Err(e) => Err(e),
        }
    }

    async fn renew_due(&mut self) -> Result<(), String> {
        for topic in Topic::ALL {
            let Some(stored) = self.stored(topic).cloned() else { continue };
            if !due(&stored, Utc::now()) {
                continue;
            }
            match parse_subscription(&stored) {
                Some((id, _, _)) if self.renew(topic, &id).await? => {}
                _ => self.create(topic).await?,
            }
        }
        Ok(())
    }

    fn topic_for(&self, subscription: &str) -> Option<Topic> {
        Topic::ALL.into_iter().find(|t| self.stored(*t).and_then(|s| parse_subscription(s)).is_some_and(|(id, _, _)| id == subscription))
    }

    async fn events(&self, notice: Notice) -> Result<Vec<LiveEvent>, String> {
        match notice {
            Notice::Chat { conversation, message, deleted: true } => Ok(vec![LiveEvent::Change { change: RemoteChange { conversation_external_id: Some(conversation), message_external_id: message, deleted: true, ..Default::default() } }]),
            Notice::Chat { conversation, .. } => Ok(vec![LiveEvent::Touched { conversation_external_id: conversation }]),
            Notice::Mail { id, deleted: true, .. } => Ok(vec![LiveEvent::Change { change: RemoteChange { message_external_id: id, deleted: true, ..Default::default() } }]),
            Notice::Mail { id, created, .. } => {
                let url = format!("{}/me/messages/{}?$select=isRead,conversationId,flag", self.provider.api, id);
                match self.provider.get_json(self.auth, &url).await {
                    Ok(item) if created => Ok(item["conversationId"].as_str().map(|c| LiveEvent::Touched { conversation_external_id: format!("mail:{}", c) }).into_iter().collect()),
                    Ok(item) => Ok(MicrosoftProvider::mail_changes(&json!({ "value": [item] })).into_iter().map(|change| LiveEvent::Change { change }).collect()),
                    Err(e) if is_gone(&e) => Ok(vec![LiveEvent::Change { change: RemoteChange { message_external_id: id, deleted: true, ..Default::default() } }]),
                    Err(e) => Err(e),
                }
            }
            Notice::Presence { user } => {
                let status = self.provider.get_presence(self.auth, &user).await?;
                Ok(vec![LiveEvent::Presence { user_external_id: user, status, text: None, emoji: None }])
            }
            Notice::Missed => Ok(vec![resync()]),
            Notice::Reauthorize { .. } | Notice::Removed { .. } => Ok(Vec::new()),
        }
    }

    async fn handle(&mut self, notice: Notice) -> Result<(), String> {
        match &notice {
            Notice::Reauthorize { subscription } => {
                if let Some(topic) = self.topic_for(subscription) {
                    if !self.renew(topic, subscription).await? {
                        self.create(topic).await?;
                        return self.send(resync()).await;
                    }
                }
                Ok(())
            }
            Notice::Removed { subscription } => {
                if let Some(topic) = self.topic_for(subscription) {
                    self.create(topic).await?;
                    return self.send(resync()).await;
                }
                Ok(())
            }
            _ => {
                let events = match self.events(notice).await {
                    Ok(events) => events,
                    Err(_) => vec![resync()],
                };
                for event in events {
                    self.send(event).await?;
                }
                Ok(())
            }
        }
    }
}

impl MicrosoftProvider {
    pub(super) async fn run_live(&self, cursors: &HashMap<String, String>, auth: &ProviderAuth, sink: LiveSink) -> Result<(), String> {
        match self.listen_hub(cursors, auth, &sink).await {
            Err(e) if e == CLOSED => Ok(()),
            other => other,
        }
    }

    async fn listen_hub(&self, cursors: &HashMap<String, String>, auth: &ProviderAuth, sink: &LiveSink) -> Result<(), String> {
        let (host, hub) = parse_hub(&self.event_hub)?;
        let refresh_token = auth.refresh_token.clone().ok_or_else(|| "The connection has no refresh token for the event hub".to_string())?;
        let credential = Arc::new(HubCredential {
            client: self.client.clone(),
            tenant: self.tenant.clone(),
            client_id: self.client_id.clone(),
            client_secret: Secret::new(self.client_secret.clone()),
            refresh_token: Secret::new(refresh_token),
        });
        credential.get_token(&[HUB_SCOPE], None).await.map_err(|_| HUB_PERMISSION.to_string())?;
        let deadline = tokio::time::Instant::now() + (auth.expires_at - Duration::minutes(TOKEN_MARGIN_MINUTES) - Utc::now()).to_std().unwrap_or_default();
        let mut session = Session { provider: self, auth, sink, state: String::new(), me: self.me_and_tenant(auth).await?.0, cursors: cursors.clone() };
        match cursors.get(STATE_CURSOR) {
            Some(state) => session.state = state.clone(),
            None => {
                let state = uuid::Uuid::new_v4().to_string();
                session.state = state.clone();
                session.put_cursor(STATE_CURSOR.to_string(), state).await?;
            }
        }
        for topic in Topic::ALL {
            session.ensure(topic).await?;
        }
        let consumer = ConsumerClient::builder().open(&host, hub, credential).await.map_err(|e| format!("The event hub {} did not open: {}", host, e))?;
        let properties = consumer.get_eventhub_properties().await.map_err(|e| format!("The event hub {} gave no partitions: {}", host, e))?;
        let from = |location: StartLocation| Some(OpenReceiverOptions { start_position: Some(StartPosition { location, ..Default::default() }), ..Default::default() });
        let mut receivers = Vec::new();
        for partition in properties.partition_ids {
            let receiver = match session.cursors.get(&partition_cursor(&partition)).filter(|o| !o.is_empty()) {
                Some(offset) => match consumer.open_receiver_on_partition(partition.clone(), from(StartLocation::Offset(offset.clone()))).await {
                    Ok(receiver) => receiver,
                    Err(_) => consumer.open_receiver_on_partition(partition.clone(), from(StartLocation::Latest)).await.map_err(|e| format!("The event hub partition {} did not open: {}", partition, e))?,
                },
                None => consumer.open_receiver_on_partition(partition.clone(), from(StartLocation::Latest)).await.map_err(|e| format!("The event hub partition {} did not open: {}", partition, e))?,
            };
            receivers.push(receiver);
        }
        let mut streams = futures::stream::select_all(receivers.iter().map(|receiver| {
            let partition = receiver.partition_id().to_string();
            Box::pin(receiver.stream_events().map(move |event| (partition.clone(), event)))
        }));
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(TICK_SECONDS));
        let mut delivered: HashSet<String> = HashSet::new();
        let outcome = loop {
            tokio::select! {
                _ = tokio::time::sleep_until(deadline) => break Ok(()),
                _ = tick.tick() => {
                    if let Err(e) = session.renew_due().await {
                        break Err(e);
                    }
                }
                next = streams.next() => match next {
                    None => break Ok(()),
                    Some((partition, Err(e))) => {
                        let key = partition_cursor(&partition);
                        if !delivered.contains(&partition) && session.cursors.get(&key).is_some_and(|o| !o.is_empty()) {
                            if let Err(closed) = session.put_cursor(key, String::new()).await {
                                break Err(closed);
                            }
                            if let Err(closed) = session.send(resync()).await {
                                break Err(closed);
                            }
                        }
                        break Err(format!("The event hub partition {} stopped: {}", partition, e));
                    }
                    Some((partition, Ok(event))) => {
                        if let Some(body) = event.event_data().body().and_then(|b| serde_json::from_slice::<Value>(b).ok()) {
                            let handled: Result<(), String> = async {
                                for notice in notices(&body, &session.state.clone()) {
                                    session.handle(notice).await?;
                                }
                                Ok(())
                            }
                            .await;
                            if let Err(e) = handled {
                                break Err(e);
                            }
                        }
                        delivered.insert(partition.clone());
                        if let Some(offset) = event.offset().clone() {
                            if let Err(e) = session.put_cursor(partition_cursor(&partition), offset).await {
                                break Err(e);
                            }
                        }
                    }
                },
            }
        };
        drop(streams);
        drop(receivers);
        let _ = consumer.close().await;
        outcome
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
    }

    #[test]
    fn the_hub_address_gives_the_host_and_the_hub_name() {
        let address = "EventHub:https://evh-dev-chatnip.servicebus.windows.net/eventhubname/graph?tenantId=nimtech.no";
        assert_eq!(parse_hub(address).unwrap(), ("evh-dev-chatnip.servicebus.windows.net".to_string(), "graph".to_string()));
        assert_eq!(parse_hub(&format!("  {}  ", address)).unwrap().1, "graph");
        assert_eq!(parse_hub("EventHub:https://ns.servicebus.windows.net/EventHubName/graph/").unwrap().1, "graph");
    }

    #[test]
    fn a_malformed_hub_address_names_what_is_wrong() {
        assert!(parse_hub("https://ns.servicebus.windows.net/eventhubname/graph").unwrap_err().contains("EventHub:"));
        assert!(parse_hub("EventHub:not a url").unwrap_err().contains("not a URL"));
        assert!(parse_hub("EventHub:mailto:someone@example.com").unwrap_err().contains("no host"));
        assert!(parse_hub("EventHub:https://ns.servicebus.windows.net/graph").unwrap_err().contains("has to look like"));
        assert!(parse_hub("EventHub:https://ns.servicebus.windows.net/eventhubname/graph/extra").unwrap_err().contains("has to look like"));
    }

    #[test]
    fn a_resource_belongs_to_its_topic() {
        assert_eq!(topic_of("chats('19:abc@unq.gbl.spaces')/messages('1')"), Some(Topic::Chats));
        assert_eq!(topic_of("/users/u1/chats/getAllMessages"), Some(Topic::Chats));
        assert_eq!(topic_of("/communications/presences?$filter=id in ('a','b')"), Some(Topic::Presence));
        assert_eq!(topic_of("Users('u1')/Messages('m1')"), Some(Topic::Mail));
        assert_eq!(topic_of("/me/messages"), Some(Topic::Mail));
        assert_eq!(topic_of("/me/events"), None);
    }

    #[test]
    fn the_quoted_ids_of_a_presence_resource_compare_without_their_order() {
        assert_eq!(quoted("/communications/presences?$filter=id in ('b','a')"), vec!["a", "b"]);
        assert_eq!(quoted("/communications/presences?$filter=id in ('b','a')"), quoted("/communications/presences?$filter=id in ('a','b')"));
        assert!(quoted("/me/messages").is_empty());
    }

    #[test]
    fn a_stored_subscription_is_id_expiry_and_lifetime() {
        let (id, expiry, lifetime) = parse_subscription("sub-1|2026-11-25T12:00:00+00:00|3540").unwrap();
        assert_eq!((id.as_str(), expiry, lifetime), ("sub-1", at("2026-11-25T12:00:00Z"), 3540));
        assert!(parse_subscription("").is_none());
        assert!(parse_subscription("|2026-11-25T12:00:00+00:00|3540").is_none());
        assert!(parse_subscription("sub-1|tomorrow|3540").is_none());
        assert!(parse_subscription("sub-1|2026-11-25T12:00:00+00:00").is_none());
        assert!(parse_subscription("sub-1|2026-11-25T12:00:00+00:00|long").is_none());
    }

    #[test]
    fn a_subscription_is_due_when_half_of_its_lifetime_is_gone() {
        let stored = "sub-1|2026-11-25T12:00:00+00:00|3600";
        assert!(!due(stored, at("2026-11-25T11:29:59Z")));
        assert!(due(stored, at("2026-11-25T11:30:00Z")));
        assert!(due(stored, at("2026-11-25T13:00:00Z")));
        assert!(due("garbage", at("2026-11-25T11:00:00Z")));
        assert!(due("", at("2026-11-25T11:00:00Z")));
    }

    #[test]
    fn notices_keep_only_the_apps_own_notifications() {
        let body = json!({ "value": [
            { "subscriptionId": "NA", "changeType": "Validation: Testing client to production connectivity", "clientState": "mine" },
            { "subscriptionId": "s1", "changeType": "created", "clientState": "theirs", "resource": "chats('c1')/messages('m1')" },
            { "subscriptionId": "s1", "changeType": "created", "resource": "chats('c1')/messages('m1')" },
            { "subscriptionId": "s1", "changeType": "created", "clientState": "mine", "resource": "chats('c1')/messages('m1')" },
            { "subscriptionId": "s1", "changeType": "created", "clientState": "mine", "resource": "/me/events('e1')" },
        ] });
        assert_eq!(notices(&body, "mine"), vec![Notice::Chat { conversation: "c1".into(), message: "m1".into(), deleted: false }]);
        assert!(notices(&json!({}), "mine").is_empty());
        assert!(notices(&json!({ "value": "x" }), "mine").is_empty());
    }

    #[test]
    fn a_chat_notification_names_the_conversation_and_the_message() {
        let item = json!({ "changeType": "deleted", "clientState": "mine", "resource": "chats('19:abc@unq.gbl.spaces')/messages('1700000000000')" });
        assert_eq!(notice(&item, "mine"), Some(Notice::Chat { conversation: "19:abc@unq.gbl.spaces".into(), message: "1700000000000".into(), deleted: true }));
        let updated = json!({ "changeType": "updated", "clientState": "mine", "resource": "chats('c1')/messages('m1')" });
        assert_eq!(notice(&updated, "mine"), Some(Notice::Chat { conversation: "c1".into(), message: "m1".into(), deleted: false }));
        let without_message = json!({ "changeType": "created", "clientState": "mine", "resource": "chats('c1')" });
        assert_eq!(notice(&without_message, "mine"), None);
    }

    #[test]
    fn a_mail_notification_carries_the_message_id_and_how_it_changed() {
        let item = |change: &str| json!({ "changeType": change, "clientState": "mine", "resource": "Users('u1')/Messages('m1')", "resourceData": { "id": "m1" } });
        assert_eq!(notice(&item("created"), "mine"), Some(Notice::Mail { id: "m1".into(), created: true, deleted: false }));
        assert_eq!(notice(&item("updated"), "mine"), Some(Notice::Mail { id: "m1".into(), created: false, deleted: false }));
        assert_eq!(notice(&item("deleted"), "mine"), Some(Notice::Mail { id: "m1".into(), created: false, deleted: true }));
        let without_data = json!({ "changeType": "created", "clientState": "mine", "resource": "Users('u1')/Messages('m1')" });
        assert_eq!(notice(&without_data, "mine"), None);
    }

    #[test]
    fn a_presence_notification_names_the_user() {
        let item = json!({ "changeType": "updated", "clientState": "mine", "resource": "/communications/presences?$filter=id in ('u1')", "resourceData": { "id": "u1" } });
        assert_eq!(notice(&item, "mine"), Some(Notice::Presence { user: "u1".into() }));
    }

    #[test]
    fn lifecycle_notifications_map_to_renew_recreate_and_resync() {
        let item = |event: &str| json!({ "subscriptionId": "s1", "lifecycleEvent": event, "clientState": "mine" });
        assert_eq!(notice(&item("reauthorizationRequired"), "mine"), Some(Notice::Reauthorize { subscription: "s1".into() }));
        assert_eq!(notice(&item("subscriptionRemoved"), "mine"), Some(Notice::Removed { subscription: "s1".into() }));
        assert_eq!(notice(&item("missed"), "mine"), Some(Notice::Missed));
        assert_eq!(notice(&item("somethingElse"), "mine"), None);
        assert_eq!(notice(&item("missed"), "other"), None);
        assert_eq!(notice(&json!({ "lifecycleEvent": "subscriptionRemoved", "clientState": "mine" }), "mine"), None);
    }
}
