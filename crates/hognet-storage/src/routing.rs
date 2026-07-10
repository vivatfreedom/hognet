use hognet_protocol::{NodeDescriptor, UserRouteAdvertisement};
use hognet_types::{EndpointId, MessageId, NodeId, Timestamp, UserId};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sqlx::Row;

use crate::{SqliteStorage, StorageError, StorageResult, int_error, sqlx_error};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredLocalRoutePolicy {
    pub local_user_id: UserId,
    pub policy_json: String,
    pub updated_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredUserRouteAdvertisement {
    pub advertisement: UserRouteAdvertisement,
    pub received_at: Timestamp,
    pub received_from_user_id: Option<UserId>,
    pub source: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredNodeDescriptorSource {
    pub node_id: NodeId,
    pub descriptor_hash: Vec<u8>,
    pub received_from_user_id: Option<UserId>,
    pub received_at: Timestamp,
    pub source: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredNodeScore {
    pub node_id: NodeId,
    pub success_count: u64,
    pub failure_count: u64,
    pub last_success_at: Option<Timestamp>,
    pub last_failure_at: Option<Timestamp>,
    pub last_latency_millis: Option<u64>,
    pub last_checked_at: Option<Timestamp>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredNodeEndpointScore {
    pub node_id: NodeId,
    pub endpoint_id: EndpointId,
    pub success_count: u64,
    pub failure_count: u64,
    pub last_success_at: Option<Timestamp>,
    pub last_failure_at: Option<Timestamp>,
    pub last_latency_millis: Option<u64>,
    pub last_effective_cost: Option<u32>,
    pub last_checked_at: Option<Timestamp>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredNodeGossipSeen {
    pub gossip_id: String,
    pub seen_at: Timestamp,
    pub expires_at: Timestamp,
}

impl SqliteStorage {
    pub(super) async fn migrate_routing_tables(&self) -> StorageResult<()> {
        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS local_route_policy (
                local_user_id TEXT PRIMARY KEY,
                policy_json TEXT NOT NULL,
                updated_at_millis INTEGER NOT NULL
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS user_route_advertisements (
                user_id TEXT PRIMARY KEY,
                advertisement_json TEXT NOT NULL,
                sequence INTEGER NOT NULL,
                issued_at_millis INTEGER NOT NULL,
                expires_at_millis INTEGER NOT NULL,
                received_at_millis INTEGER NOT NULL,
                received_from_user_id TEXT,
                source TEXT NOT NULL
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS node_descriptors (
                node_id TEXT PRIMARY KEY,
                descriptor_json TEXT NOT NULL,
                updated_at_millis INTEGER NOT NULL
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS node_descriptor_sources (
                node_id TEXT NOT NULL,
                descriptor_hash BLOB NOT NULL,
                received_from_key TEXT NOT NULL DEFAULT 'anonymous:',
                received_from_user_id TEXT,
                received_at_millis INTEGER NOT NULL,
                source TEXT NOT NULL,
                PRIMARY KEY (node_id, descriptor_hash, received_from_key)
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;
        self.ensure_column(
            "node_descriptor_sources",
            "received_from_key",
            "TEXT NOT NULL DEFAULT 'anonymous:'",
        )
        .await?;
        sqlx::query(
            r#"
            UPDATE node_descriptor_sources
            SET received_from_key = CASE
                WHEN received_from_user_id IS NULL THEN 'anonymous:'
                ELSE 'user:' || received_from_user_id
            END
            WHERE received_from_key = ''
                OR received_from_key = 'anonymous:'
                OR received_from_key IS NULL
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;
        sqlx::query(
            r#"
            DELETE FROM node_descriptor_sources
            WHERE EXISTS (
                SELECT 1
                FROM node_descriptor_sources newer
                WHERE newer.node_id = node_descriptor_sources.node_id
                    AND newer.descriptor_hash = node_descriptor_sources.descriptor_hash
                    AND newer.received_from_key = node_descriptor_sources.received_from_key
                    AND (
                        newer.received_at_millis > node_descriptor_sources.received_at_millis
                        OR (
                            newer.received_at_millis = node_descriptor_sources.received_at_millis
                            AND newer.rowid > node_descriptor_sources.rowid
                        )
                    )
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;
        sqlx::query(
            r#"
            CREATE UNIQUE INDEX IF NOT EXISTS idx_node_descriptor_sources_source_key
            ON node_descriptor_sources (node_id, descriptor_hash, received_from_key)
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS node_gossip_seen (
                gossip_id TEXT PRIMARY KEY,
                seen_at_millis INTEGER NOT NULL,
                expires_at_millis INTEGER NOT NULL
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS node_scores (
                node_id TEXT PRIMARY KEY,
                success_count INTEGER NOT NULL,
                failure_count INTEGER NOT NULL,
                last_success_at_millis INTEGER,
                last_failure_at_millis INTEGER,
                last_latency_millis INTEGER,
                last_checked_at_millis INTEGER
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS node_endpoint_scores (
                node_id TEXT NOT NULL,
                endpoint_id TEXT NOT NULL,
                success_count INTEGER NOT NULL,
                failure_count INTEGER NOT NULL,
                last_success_at_millis INTEGER,
                last_failure_at_millis INTEGER,
                last_latency_millis INTEGER,
                last_effective_cost INTEGER,
                last_checked_at_millis INTEGER,
                PRIMARY KEY (node_id, endpoint_id)
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS route_query_seen (
                query_id TEXT PRIMARY KEY,
                target_user_id TEXT NOT NULL,
                received_from_user_id TEXT,
                seen_at_millis INTEGER NOT NULL,
                expires_at_millis INTEGER NOT NULL
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS route_query_reverse_routes (
                query_id TEXT PRIMARY KEY,
                previous_hop_user_id TEXT NOT NULL,
                expires_at_millis INTEGER NOT NULL
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn save_node_descriptor(
        &self,
        descriptor: NodeDescriptor,
        updated_at_millis: i64,
    ) -> StorageResult<()> {
        let descriptor_json = serialize_json(&descriptor)?;

        sqlx::query(
            r#"
            INSERT INTO node_descriptors (node_id, descriptor_json, updated_at_millis)
            VALUES (?, ?, ?)
            ON CONFLICT(node_id) DO UPDATE SET
                descriptor_json = excluded.descriptor_json,
                updated_at_millis = excluded.updated_at_millis
            "#,
        )
        .bind(descriptor.node_id.0)
        .bind(descriptor_json)
        .bind(updated_at_millis)
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn get_node_descriptor(
        &self,
        node_id: &NodeId,
    ) -> StorageResult<Option<NodeDescriptor>> {
        let descriptor_json = sqlx::query_scalar::<_, String>(
            r#"
            SELECT descriptor_json
            FROM node_descriptors
            WHERE node_id = ?
            "#,
        )
        .bind(&node_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(sqlx_error)?;

        descriptor_json
            .map(|value| deserialize_json(&value))
            .transpose()
    }

    pub async fn delete_node_descriptor(&self, node_id: &NodeId) -> StorageResult<()> {
        sqlx::query("DELETE FROM node_endpoint_scores WHERE node_id = ?")
            .bind(&node_id.0)
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;
        sqlx::query("DELETE FROM node_scores WHERE node_id = ?")
            .bind(&node_id.0)
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;
        sqlx::query("DELETE FROM node_descriptor_sources WHERE node_id = ?")
            .bind(&node_id.0)
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;
        sqlx::query("DELETE FROM node_descriptors WHERE node_id = ?")
            .bind(&node_id.0)
            .execute(&self.pool)
            .await
            .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn list_node_descriptors(&self) -> StorageResult<Vec<NodeDescriptor>> {
        let rows = sqlx::query(
            r#"
            SELECT descriptor_json
            FROM node_descriptors
            ORDER BY node_id
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        rows.into_iter()
            .map(|row| {
                let descriptor_json: String = row.try_get("descriptor_json").map_err(sqlx_error)?;
                deserialize_json(&descriptor_json)
            })
            .collect()
    }

    pub async fn record_node_descriptor_source(
        &self,
        source: StoredNodeDescriptorSource,
    ) -> StorageResult<()> {
        let received_from_key = received_from_key(source.received_from_user_id.as_ref());

        sqlx::query(
            r#"
            INSERT INTO node_descriptor_sources (
                node_id,
                descriptor_hash,
                received_from_key,
                received_from_user_id,
                received_at_millis,
                source
            )
            VALUES (?, ?, ?, ?, ?, ?)
            ON CONFLICT(node_id, descriptor_hash, received_from_key) DO UPDATE SET
                received_from_user_id = excluded.received_from_user_id,
                received_at_millis = excluded.received_at_millis,
                source = excluded.source
            "#,
        )
        .bind(source.node_id.0)
        .bind(source.descriptor_hash)
        .bind(received_from_key)
        .bind(source.received_from_user_id.map(|user_id| user_id.0))
        .bind(source.received_at.0)
        .bind(source.source)
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn list_node_descriptor_sources(
        &self,
        node_id: &NodeId,
    ) -> StorageResult<Vec<StoredNodeDescriptorSource>> {
        let rows = sqlx::query(
            r#"
            SELECT node_id, descriptor_hash, received_from_user_id, received_at_millis, source
            FROM node_descriptor_sources
            WHERE node_id = ?
            ORDER BY received_at_millis, descriptor_hash, received_from_user_id
            "#,
        )
        .bind(&node_id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        rows.into_iter().map(stored_descriptor_source).collect()
    }

    pub async fn list_all_node_descriptor_sources(
        &self,
    ) -> StorageResult<Vec<StoredNodeDescriptorSource>> {
        let rows = sqlx::query(
            r#"
            SELECT node_id, descriptor_hash, received_from_user_id, received_at_millis, source
            FROM node_descriptor_sources
            ORDER BY node_id, descriptor_hash, received_from_user_id
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        rows.into_iter().map(stored_descriptor_source).collect()
    }

    pub async fn save_local_route_policy(
        &self,
        local_user_id: UserId,
        policy_json: String,
        updated_at_millis: i64,
    ) -> StorageResult<()> {
        sqlx::query(
            r#"
            INSERT INTO local_route_policy (local_user_id, policy_json, updated_at_millis)
            VALUES (?, ?, ?)
            ON CONFLICT(local_user_id) DO UPDATE SET
                policy_json = excluded.policy_json,
                updated_at_millis = excluded.updated_at_millis
            "#,
        )
        .bind(local_user_id.0)
        .bind(policy_json)
        .bind(updated_at_millis)
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn load_local_route_policy(
        &self,
        local_user_id: &UserId,
    ) -> StorageResult<Option<StoredLocalRoutePolicy>> {
        let row = sqlx::query(
            r#"
            SELECT local_user_id, policy_json, updated_at_millis
            FROM local_route_policy
            WHERE local_user_id = ?
            "#,
        )
        .bind(&local_user_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(sqlx_error)?;

        row.map(stored_local_route_policy).transpose()
    }

    pub async fn list_local_route_policies(&self) -> StorageResult<Vec<StoredLocalRoutePolicy>> {
        let rows = sqlx::query(
            r#"
            SELECT local_user_id, policy_json, updated_at_millis
            FROM local_route_policy
            ORDER BY local_user_id
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        rows.into_iter().map(stored_local_route_policy).collect()
    }

    pub async fn save_user_route_advertisement(
        &self,
        advertisement: UserRouteAdvertisement,
        received_at_millis: i64,
        received_from_user_id: Option<UserId>,
        source: String,
    ) -> StorageResult<()> {
        let advertisement_json = serialize_json(&advertisement)?;
        let sequence = i64::try_from(advertisement.sequence).map_err(int_error)?;
        let user_id = advertisement.user_id.0;
        let received_from_user_id = received_from_user_id.map(|user_id| user_id.0);
        let mut tx = self.pool.begin().await.map_err(sqlx_error)?;

        sqlx::query(
            r#"
            INSERT INTO user_route_advertisements (
                user_id,
                advertisement_json,
                sequence,
                issued_at_millis,
                expires_at_millis,
                received_at_millis,
                received_from_user_id,
                source
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(user_id) DO UPDATE SET
                advertisement_json = excluded.advertisement_json,
                sequence = excluded.sequence,
                issued_at_millis = excluded.issued_at_millis,
                expires_at_millis = excluded.expires_at_millis,
                received_at_millis = excluded.received_at_millis,
                received_from_user_id = excluded.received_from_user_id,
                source = excluded.source
            WHERE user_route_advertisements.sequence < excluded.sequence
            "#,
        )
        .bind(&user_id)
        .bind(&advertisement_json)
        .bind(sequence)
        .bind(advertisement.issued_at.0)
        .bind(advertisement.expires_at.0)
        .bind(received_at_millis)
        .bind(received_from_user_id)
        .bind(source)
        .execute(&mut *tx)
        .await
        .map_err(sqlx_error)?;

        let row = sqlx::query(
            r#"
            SELECT advertisement_json, sequence
            FROM user_route_advertisements
            WHERE user_id = ?
            "#,
        )
        .bind(&user_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(sqlx_error)?;
        let stored_sequence: i64 = row.try_get("sequence").map_err(sqlx_error)?;
        let stored_json: String = row.try_get("advertisement_json").map_err(sqlx_error)?;

        if stored_sequence == sequence && stored_json != advertisement_json {
            return Err(StorageError::Backend(
                "route advertisement sequence conflict".to_owned(),
            ));
        }

        tx.commit().await.map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn get_user_route_advertisement(
        &self,
        user_id: &UserId,
    ) -> StorageResult<Option<StoredUserRouteAdvertisement>> {
        let row = sqlx::query(
            r#"
            SELECT advertisement_json, received_at_millis, received_from_user_id, source
            FROM user_route_advertisements
            WHERE user_id = ?
            "#,
        )
        .bind(&user_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(sqlx_error)?;

        row.map(stored_user_route_advertisement).transpose()
    }

    pub async fn list_user_route_advertisements(
        &self,
    ) -> StorageResult<Vec<StoredUserRouteAdvertisement>> {
        let rows = sqlx::query(
            r#"
            SELECT advertisement_json, received_at_millis, received_from_user_id, source
            FROM user_route_advertisements
            ORDER BY user_id
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        rows.into_iter()
            .map(stored_user_route_advertisement)
            .collect()
    }

    pub async fn record_node_gossip_seen(
        &self,
        gossip_id: String,
        seen_at_millis: i64,
        expires_at_millis: i64,
    ) -> StorageResult<()> {
        sqlx::query(
            r#"
            INSERT INTO node_gossip_seen (gossip_id, seen_at_millis, expires_at_millis)
            VALUES (?, ?, ?)
            ON CONFLICT(gossip_id) DO UPDATE SET
                seen_at_millis = excluded.seen_at_millis,
                expires_at_millis = excluded.expires_at_millis
            "#,
        )
        .bind(gossip_id)
        .bind(seen_at_millis)
        .bind(expires_at_millis)
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn has_seen_node_gossip(&self, gossip_id: &str, now: i64) -> StorageResult<bool> {
        let exists = sqlx::query_scalar::<_, i64>(
            r#"
            SELECT EXISTS(
                SELECT 1
                FROM node_gossip_seen
                WHERE gossip_id = ? AND expires_at_millis > ?
            )
            "#,
        )
        .bind(gossip_id)
        .bind(now)
        .fetch_one(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(exists != 0)
    }

    pub async fn expire_node_gossip_seen(&self, now: i64) -> StorageResult<()> {
        sqlx::query(
            r#"
            DELETE FROM node_gossip_seen
            WHERE expires_at_millis <= ?
            "#,
        )
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn record_route_query_seen(
        &self,
        query_id: MessageId,
        target_user_id: UserId,
        received_from_user_id: Option<UserId>,
        seen_at_millis: i64,
        expires_at_millis: i64,
    ) -> StorageResult<()> {
        sqlx::query(
            r#"
            INSERT INTO route_query_seen (
                query_id,
                target_user_id,
                received_from_user_id,
                seen_at_millis,
                expires_at_millis
            )
            VALUES (?, ?, ?, ?, ?)
            ON CONFLICT(query_id) DO UPDATE SET
                target_user_id = excluded.target_user_id,
                received_from_user_id = excluded.received_from_user_id,
                seen_at_millis = excluded.seen_at_millis,
                expires_at_millis = excluded.expires_at_millis
            "#,
        )
        .bind(query_id.0)
        .bind(target_user_id.0)
        .bind(received_from_user_id.map(|user_id| user_id.0))
        .bind(seen_at_millis)
        .bind(expires_at_millis)
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn has_seen_route_query(
        &self,
        query_id: &MessageId,
        now_millis: i64,
    ) -> StorageResult<bool> {
        let exists = sqlx::query_scalar::<_, i64>(
            r#"
            SELECT EXISTS(
                SELECT 1
                FROM route_query_seen
                WHERE query_id = ? AND expires_at_millis > ?
            )
            "#,
        )
        .bind(&query_id.0)
        .bind(now_millis)
        .fetch_one(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(exists != 0)
    }

    pub async fn get_route_query_seen_target_user_id(
        &self,
        query_id: &MessageId,
        now_millis: i64,
    ) -> StorageResult<Option<UserId>> {
        let target_user_id = sqlx::query_scalar::<_, String>(
            r#"
            SELECT target_user_id
            FROM route_query_seen
            WHERE query_id = ? AND expires_at_millis > ?
            "#,
        )
        .bind(&query_id.0)
        .bind(now_millis)
        .fetch_optional(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(target_user_id.map(UserId))
    }

    pub async fn expire_route_query_seen(&self, now_millis: i64) -> StorageResult<()> {
        sqlx::query(
            r#"
            DELETE FROM route_query_seen
            WHERE expires_at_millis <= ?
            "#,
        )
        .bind(now_millis)
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn save_route_query_reverse_route(
        &self,
        query_id: MessageId,
        previous_hop_user_id: UserId,
        expires_at_millis: i64,
    ) -> StorageResult<()> {
        sqlx::query(
            r#"
            INSERT INTO route_query_reverse_routes (
                query_id,
                previous_hop_user_id,
                expires_at_millis
            )
            VALUES (?, ?, ?)
            ON CONFLICT(query_id) DO UPDATE SET
                previous_hop_user_id = excluded.previous_hop_user_id,
                expires_at_millis = excluded.expires_at_millis
            "#,
        )
        .bind(query_id.0)
        .bind(previous_hop_user_id.0)
        .bind(expires_at_millis)
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn get_route_query_reverse_route(
        &self,
        query_id: &MessageId,
        now_millis: i64,
    ) -> StorageResult<Option<UserId>> {
        let previous_hop_user_id = sqlx::query_scalar::<_, String>(
            r#"
            SELECT previous_hop_user_id
            FROM route_query_reverse_routes
            WHERE query_id = ? AND expires_at_millis > ?
            "#,
        )
        .bind(&query_id.0)
        .bind(now_millis)
        .fetch_optional(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(previous_hop_user_id.map(UserId))
    }

    pub async fn expire_route_query_reverse_routes(&self, now_millis: i64) -> StorageResult<()> {
        sqlx::query(
            r#"
            DELETE FROM route_query_reverse_routes
            WHERE expires_at_millis <= ?
            "#,
        )
        .bind(now_millis)
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn save_node_score(&self, score: StoredNodeScore) -> StorageResult<()> {
        sqlx::query(
            r#"
            INSERT INTO node_scores (
                node_id,
                success_count,
                failure_count,
                last_success_at_millis,
                last_failure_at_millis,
                last_latency_millis,
                last_checked_at_millis
            )
            VALUES (?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(node_id) DO UPDATE SET
                success_count = excluded.success_count,
                failure_count = excluded.failure_count,
                last_success_at_millis = excluded.last_success_at_millis,
                last_failure_at_millis = excluded.last_failure_at_millis,
                last_latency_millis = excluded.last_latency_millis,
                last_checked_at_millis = excluded.last_checked_at_millis
            "#,
        )
        .bind(score.node_id.0)
        .bind(u64_to_i64(score.success_count)?)
        .bind(u64_to_i64(score.failure_count)?)
        .bind(score.last_success_at.map(|timestamp| timestamp.0))
        .bind(score.last_failure_at.map(|timestamp| timestamp.0))
        .bind(score.last_latency_millis.map(u64_to_i64).transpose()?)
        .bind(score.last_checked_at.map(|timestamp| timestamp.0))
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn get_node_score(&self, node_id: &NodeId) -> StorageResult<Option<StoredNodeScore>> {
        let row = sqlx::query(
            r#"
            SELECT
                node_id,
                success_count,
                failure_count,
                last_success_at_millis,
                last_failure_at_millis,
                last_latency_millis,
                last_checked_at_millis
            FROM node_scores
            WHERE node_id = ?
            "#,
        )
        .bind(&node_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(sqlx_error)?;

        row.map(stored_node_score).transpose()
    }

    pub async fn save_node_endpoint_score(
        &self,
        score: StoredNodeEndpointScore,
    ) -> StorageResult<()> {
        sqlx::query(
            r#"
            INSERT INTO node_endpoint_scores (
                node_id,
                endpoint_id,
                success_count,
                failure_count,
                last_success_at_millis,
                last_failure_at_millis,
                last_latency_millis,
                last_effective_cost,
                last_checked_at_millis
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(node_id, endpoint_id) DO UPDATE SET
                success_count = excluded.success_count,
                failure_count = excluded.failure_count,
                last_success_at_millis = excluded.last_success_at_millis,
                last_failure_at_millis = excluded.last_failure_at_millis,
                last_latency_millis = excluded.last_latency_millis,
                last_effective_cost = excluded.last_effective_cost,
                last_checked_at_millis = excluded.last_checked_at_millis
            "#,
        )
        .bind(score.node_id.0)
        .bind(score.endpoint_id.0)
        .bind(u64_to_i64(score.success_count)?)
        .bind(u64_to_i64(score.failure_count)?)
        .bind(score.last_success_at.map(|timestamp| timestamp.0))
        .bind(score.last_failure_at.map(|timestamp| timestamp.0))
        .bind(score.last_latency_millis.map(u64_to_i64).transpose()?)
        .bind(score.last_effective_cost.map(i64::from))
        .bind(score.last_checked_at.map(|timestamp| timestamp.0))
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn get_node_endpoint_score(
        &self,
        node_id: &NodeId,
        endpoint_id: &EndpointId,
    ) -> StorageResult<Option<StoredNodeEndpointScore>> {
        let row = sqlx::query(
            r#"
            SELECT
                node_id,
                endpoint_id,
                success_count,
                failure_count,
                last_success_at_millis,
                last_failure_at_millis,
                last_latency_millis,
                last_effective_cost,
                last_checked_at_millis
            FROM node_endpoint_scores
            WHERE node_id = ? AND endpoint_id = ?
            "#,
        )
        .bind(&node_id.0)
        .bind(&endpoint_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(sqlx_error)?;

        row.map(stored_node_endpoint_score).transpose()
    }

    pub async fn list_node_endpoint_scores(
        &self,
        node_id: &NodeId,
    ) -> StorageResult<Vec<StoredNodeEndpointScore>> {
        let rows = sqlx::query(
            r#"
            SELECT
                node_id,
                endpoint_id,
                success_count,
                failure_count,
                last_success_at_millis,
                last_failure_at_millis,
                last_latency_millis,
                last_effective_cost,
                last_checked_at_millis
            FROM node_endpoint_scores
            WHERE node_id = ?
            ORDER BY endpoint_id
            "#,
        )
        .bind(&node_id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        rows.into_iter().map(stored_node_endpoint_score).collect()
    }
}

fn stored_local_route_policy(
    row: sqlx::sqlite::SqliteRow,
) -> StorageResult<StoredLocalRoutePolicy> {
    Ok(StoredLocalRoutePolicy {
        local_user_id: UserId(row.try_get("local_user_id").map_err(sqlx_error)?),
        policy_json: row.try_get("policy_json").map_err(sqlx_error)?,
        updated_at: Timestamp(row.try_get("updated_at_millis").map_err(sqlx_error)?),
    })
}

fn stored_user_route_advertisement(
    row: sqlx::sqlite::SqliteRow,
) -> StorageResult<StoredUserRouteAdvertisement> {
    let advertisement_json: String = row.try_get("advertisement_json").map_err(sqlx_error)?;
    let received_from_user_id = row
        .try_get::<Option<String>, _>("received_from_user_id")
        .map_err(sqlx_error)?
        .map(UserId);

    Ok(StoredUserRouteAdvertisement {
        advertisement: deserialize_json(&advertisement_json)?,
        received_at: Timestamp(row.try_get("received_at_millis").map_err(sqlx_error)?),
        received_from_user_id,
        source: row.try_get("source").map_err(sqlx_error)?,
    })
}

fn stored_descriptor_source(
    row: sqlx::sqlite::SqliteRow,
) -> StorageResult<StoredNodeDescriptorSource> {
    let received_from_user_id = row
        .try_get::<Option<String>, _>("received_from_user_id")
        .map_err(sqlx_error)?
        .map(UserId);

    Ok(StoredNodeDescriptorSource {
        node_id: NodeId(row.try_get("node_id").map_err(sqlx_error)?),
        descriptor_hash: row.try_get("descriptor_hash").map_err(sqlx_error)?,
        received_from_user_id,
        received_at: Timestamp(row.try_get("received_at_millis").map_err(sqlx_error)?),
        source: row.try_get("source").map_err(sqlx_error)?,
    })
}

fn stored_node_score(row: sqlx::sqlite::SqliteRow) -> StorageResult<StoredNodeScore> {
    Ok(StoredNodeScore {
        node_id: NodeId(row.try_get("node_id").map_err(sqlx_error)?),
        success_count: i64_to_u64(row.try_get("success_count").map_err(sqlx_error)?)?,
        failure_count: i64_to_u64(row.try_get("failure_count").map_err(sqlx_error)?)?,
        last_success_at: optional_timestamp(&row, "last_success_at_millis")?,
        last_failure_at: optional_timestamp(&row, "last_failure_at_millis")?,
        last_latency_millis: optional_u64(&row, "last_latency_millis")?,
        last_checked_at: optional_timestamp(&row, "last_checked_at_millis")?,
    })
}

fn stored_node_endpoint_score(
    row: sqlx::sqlite::SqliteRow,
) -> StorageResult<StoredNodeEndpointScore> {
    Ok(StoredNodeEndpointScore {
        node_id: NodeId(row.try_get("node_id").map_err(sqlx_error)?),
        endpoint_id: EndpointId(row.try_get("endpoint_id").map_err(sqlx_error)?),
        success_count: i64_to_u64(row.try_get("success_count").map_err(sqlx_error)?)?,
        failure_count: i64_to_u64(row.try_get("failure_count").map_err(sqlx_error)?)?,
        last_success_at: optional_timestamp(&row, "last_success_at_millis")?,
        last_failure_at: optional_timestamp(&row, "last_failure_at_millis")?,
        last_latency_millis: optional_u64(&row, "last_latency_millis")?,
        last_effective_cost: optional_u32(&row, "last_effective_cost")?,
        last_checked_at: optional_timestamp(&row, "last_checked_at_millis")?,
    })
}

fn serialize_json<T: Serialize>(value: &T) -> StorageResult<String> {
    serde_json::to_string(value).map_err(|error| StorageError::Backend(error.to_string()))
}

fn deserialize_json<T: DeserializeOwned>(value: &str) -> StorageResult<T> {
    serde_json::from_str(value).map_err(|error| StorageError::Backend(error.to_string()))
}

fn received_from_key(received_from_user_id: Option<&UserId>) -> String {
    received_from_user_id
        .map(|user_id| format!("user:{}", user_id.0))
        .unwrap_or_else(|| "anonymous:".to_owned())
}

fn u64_to_i64(value: u64) -> StorageResult<i64> {
    i64::try_from(value).map_err(int_error)
}

fn i64_to_u64(value: i64) -> StorageResult<u64> {
    u64::try_from(value).map_err(int_error)
}

fn optional_timestamp(
    row: &sqlx::sqlite::SqliteRow,
    column: &str,
) -> StorageResult<Option<Timestamp>> {
    Ok(row
        .try_get::<Option<i64>, _>(column)
        .map_err(sqlx_error)?
        .map(Timestamp))
}

fn optional_u64(row: &sqlx::sqlite::SqliteRow, column: &str) -> StorageResult<Option<u64>> {
    row.try_get::<Option<i64>, _>(column)
        .map_err(sqlx_error)?
        .map(i64_to_u64)
        .transpose()
}

fn optional_u32(row: &sqlx::sqlite::SqliteRow, column: &str) -> StorageResult<Option<u32>> {
    row.try_get::<Option<i64>, _>(column)
        .map_err(sqlx_error)?
        .map(u32::try_from)
        .transpose()
        .map_err(int_error)
}
