// The Attendant: Sovereign Edition (BASE)
// Copyright (c) 2026 Kaine Mathew Couture
// All rights reserved.
//
// Sovereign AI Technologies Inc. is a planned business name.
// All intellectual property rights are currently held by the author.
// Upon formal incorporation, rights will be assigned to the corporate entity.
//
// This file is part of the open core of BASE and is licensed under the MIT License.
// See LICENSE in the project root for full terms.
//
//! libp2p QUIC transport + gossipsub for `SyncMessage` wire format.

use crate::types::SyncMessage;
use anyhow::{anyhow, Context, Result};
use futures::StreamExt;
use libp2p::gossipsub::{self, IdentTopic, MessageAuthenticity};
use libp2p::identity::Keypair;
use libp2p::swarm::NetworkBehaviour;
use libp2p::swarm::SwarmEvent;
use libp2p::{mdns, PeerId, Swarm, SwarmBuilder};
use std::time::Duration;
use tokio::sync::mpsc;

pub fn gossip_topic(estate_id: &str) -> IdentTopic {
    IdentTopic::new(format!("ta-mesh/{estate_id}/sync"))
}

#[derive(NetworkBehaviour)]
pub struct MeshBehaviour {
    pub gossipsub: gossipsub::Behaviour,
    pub mdns: mdns::tokio::Behaviour,
}

pub struct Libp2pTransport {
    peer_id: PeerId,
    swarm: Swarm<MeshBehaviour>,
}

impl Libp2pTransport {
    pub fn spawn(
        estate_id: &str,
    ) -> Result<(
        PeerId,
        mpsc::UnboundedReceiver<SyncMessage>,
        mpsc::UnboundedSender<SyncMessage>,
    )> {
        let (peer_id, mut swarm) = build_swarm(estate_id)?;
        let (inbound_tx, inbound_rx) = mpsc::unbounded_channel();
        let (outbound_tx, mut outbound_rx) = mpsc::unbounded_channel();

        let estate_loop = estate_id.to_string();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    event = swarm.select_next_some() => {
                        if let SwarmEvent::Behaviour(event) = event {
                            if let MeshBehaviourEvent::Gossipsub(gossipsub::Event::Message { message, .. }) = event {
                                if let Ok(sync_msg) = postcard::from_bytes::<SyncMessage>(&message.data) {
                                    let _ = inbound_tx.send(sync_msg);
                                }
                            }
                        }
                    }
                    maybe_msg = outbound_rx.recv() => {
                        match maybe_msg {
                            Some(msg) => {
                                if let Err(e) = publish_on(&mut swarm, &estate_loop, &msg) {
                                    tracing::warn!("gossipsub publish failed: {e}");
                                }
                            }
                            None => break,
                        }
                    }
                }
            }
        });

        Ok((peer_id, inbound_rx, outbound_tx))
    }
}

fn build_swarm(estate_id: &str) -> Result<(PeerId, Swarm<MeshBehaviour>)> {
    let keypair = Keypair::generate_ed25519();
    let peer_id = PeerId::from(keypair.public());

    let gossipsub_config = gossipsub::ConfigBuilder::default()
        .heartbeat_interval(Duration::from_secs(10))
        .validation_mode(gossipsub::ValidationMode::Strict)
        .build()
        .context("build gossipsub config")?;

    let gossipsub = gossipsub::Behaviour::new(
        MessageAuthenticity::Signed(keypair.clone()),
        gossipsub_config,
    )
    .map_err(|e| anyhow!("gossipsub behaviour: {e}"))?;

    let mdns = mdns::tokio::Behaviour::new(mdns::Config::default(), peer_id)
        .map_err(|e| anyhow!("mdns behaviour: {e}"))?;

    let behaviour = MeshBehaviour { gossipsub, mdns };

    let mut swarm = SwarmBuilder::with_existing_identity(keypair)
        .with_tokio()
        .with_quic()
        .with_behaviour(|_| behaviour)
        .map_err(|e| anyhow!("swarm behaviour: {e}"))?
        .with_swarm_config(|cfg| cfg.with_idle_connection_timeout(Duration::from_secs(60)))
        .build();

    let topic = gossip_topic(estate_id);
    swarm
        .behaviour_mut()
        .gossipsub
        .subscribe(&topic)
        .map_err(|e| anyhow!("gossipsub subscribe: {e}"))?;

    swarm
        .listen_on("/ip4/0.0.0.0/udp/0/quic-v1".parse()?)
        .context("listen on QUIC")?;

    Ok((peer_id, swarm))
}

fn publish_on(
    swarm: &mut Swarm<MeshBehaviour>,
    estate_id: &str,
    message: &SyncMessage,
) -> Result<()> {
    let bytes = postcard::to_allocvec(message).context("encode SyncMessage")?;
    let topic = gossip_topic(estate_id);
    swarm
        .behaviour_mut()
        .gossipsub
        .publish(topic, bytes)
        .map_err(|e| anyhow!("gossipsub publish: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::SyncPayload;

    #[test]
    fn gossip_topic_is_estate_scoped() {
        let topic = gossip_topic("estate-123");
        assert!(topic.to_string().contains("estate-123"));
    }

    #[test]
    fn sync_message_postcard_roundtrip() {
        let msg = SyncMessage {
            from: "peer-a".into(),
            to: None,
            payload: SyncPayload::Heartbeat {
                device_type: "parent".into(),
                battery_pct: Some(88),
            },
            timestamp: 42,
        };
        let bytes = postcard::to_allocvec(&msg).unwrap();
        let decoded: SyncMessage = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(decoded, msg);
    }
}
