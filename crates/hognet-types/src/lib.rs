use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct UserId(pub String);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct DeviceId(pub String);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct NodeId(pub String);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct EndpointId(pub String);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct RelayId(pub String);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct InviteId(pub String);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct MessageId(pub String);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct CallId(pub String);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct CallEventId(pub String);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct FileId(pub String);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct FileTransferId(pub String);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct BlobId(pub String);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct BlobSessionId(pub String);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Timestamp(pub i64);

#[cfg(test)]
mod tests {
    use super::{
        BlobId, BlobSessionId, CallEventId, CallId, EndpointId, FileId, FileTransferId, NodeId,
    };

    #[test]
    fn file_related_ids_are_plain_newtypes() {
        let file_id = FileId("file:1".to_owned());
        let transfer_id = FileTransferId("transfer:1".to_owned());
        let call_id = CallId("call:1".to_owned());
        let call_event_id = CallEventId("call-event:1".to_owned());
        let node_id = NodeId("node:1".to_owned());
        let endpoint_id = EndpointId("endpoint:1".to_owned());
        let blob_id = BlobId("blob:1".to_owned());
        let session_id = BlobSessionId("blob-session:1".to_owned());

        assert_eq!(file_id.0, "file:1");
        assert_eq!(transfer_id.0, "transfer:1");
        assert_eq!(call_id.0, "call:1");
        assert_eq!(call_event_id.0, "call-event:1");
        assert_eq!(node_id.0, "node:1");
        assert_eq!(endpoint_id.0, "endpoint:1");
        assert_eq!(blob_id.0, "blob:1");
        assert_eq!(session_id.0, "blob-session:1");
    }
}
