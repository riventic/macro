use super::*;
use crate::dss_internal::DssInternalClient;

impl SyncSession {
    pub(crate) async fn validate_sockets(&self, sender: Option<&WebSocket>) -> Result<bool> {
        let key = self.document_id().await?;
        match session_kind_from_storage_key(&key) {
            SessionKind::Document => self.validate_document_sockets(&key, sender).await,
            SessionKind::Surface => self.validate_surface_sockets(sender).await,
        }
    }

    /// The caller holds mutation_barrier through the following send or mutation.
    /// A closing socket can still appear in get_websockets, so select recipients
    /// explicitly instead of relying on the close handshake to finish.
    pub(super) async fn validate_document_sockets(
        &self,
        document_id: &str,
        sender: Option<&WebSocket>,
    ) -> Result<bool> {
        self.document_recipients.lock("reset recipients").clear();
        let sockets = self.state.get_websockets();
        if sockets.is_empty() {
            return Ok(sender.is_none());
        }

        let mut users = BTreeSet::new();
        let mut peers = Vec::with_capacity(sockets.len());
        for socket in sockets {
            let mut wsm = Wsm::new(self, &socket);
            wsm.maybe_update_ws_meta_map().await?;
            let id = wsm.get_ws_id()?.to_owned();
            let metas = self.ws_meta_map.lock("document principals");
            let meta = metas.get(&id).ok_or("missing socket metadata")?;
            users.insert(meta.user_id.clone());
            peers.push((socket, id));
        }

        let Ok(levels) = DssInternalClient::new(&self.env)
            .document_access(document_id, &users)
            .await
        else {
            for (socket, _) in peers {
                close_peer(&socket, 1011, "cannot verify document access");
            }
            return Ok(sender.is_none());
        };
        let metas = self.ws_meta_map.lock("check document grants");
        let mut recipients = self
            .document_recipients
            .lock("verified document recipients");
        for (socket, id) in peers {
            if metas.get(&id).is_some_and(|meta| {
                meta.session_kind == SessionKind::Document
                    && meta.access_level.still_allowed(levels.get(&meta.user_id))
            }) {
                recipients.insert(id);
            } else {
                close_peer(&socket, 1008, "document access changed");
            }
        }
        Ok(sender
            .is_none_or(|ws| get_ws_id(&self.state, ws).is_ok_and(|id| recipients.contains(&id))))
    }
}

fn close_peer(socket: &WebSocket, code: u16, reason: &str) {
    if let Err(error) = socket.close(Some(code), Some(reason)) {
        warn!(?error, "could not close excluded document peer");
    }
}
