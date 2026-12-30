# PFCP Messages Reference

Catalog of all **25** PFCP message types defined in 3GPP TS 29.244 Release 18 and implemented in [`src/message/mod.rs`](../../src/message/mod.rs).

For exact builder signatures and `.build()` vs `.marshal()` return types, see [api-cheatsheet.md](api-cheatsheet.md). For copy-paste examples, see [cookbook.md](../guides/cookbook.md).

## Summary Matrix

| Category | Messages | SEID in Header | Count |
|---|---|---:|---:|
| Node Management | `HeartbeatRequest` (1), `HeartbeatResponse` (2) | No | 2 |
| PFD Management | `PfdManagementRequest` (3), `PfdManagementResponse` (4) | No | 2 |
| Association Management | `AssociationSetupRequest` (5), `AssociationSetupResponse` (6), `AssociationUpdateRequest` (7), `AssociationUpdateResponse` (8), `AssociationReleaseRequest` (9), `AssociationReleaseResponse` (10) | No | 6 |
| Version Management | `VersionNotSupportedResponse` (11) | No | 1 |
| Node Reporting | `NodeReportRequest` (12), `NodeReportResponse` (13) | No | 2 |
| Session Set Management | `SessionSetDeletionRequest` (14), `SessionSetDeletionResponse` (15), `SessionSetModificationRequest` (16), `SessionSetModificationResponse` (17) | No | 4 |
| Session Management | `SessionEstablishmentRequest` (50), `SessionEstablishmentResponse` (51), `SessionModificationRequest` (52), `SessionModificationResponse` (53), `SessionDeletionRequest` (54), `SessionDeletionResponse` (55), `SessionReportRequest` (56), `SessionReportResponse` (57) | Yes | 8 |
| **Total** | | | **25** |

---

## 1. Node Management Messages

### `HeartbeatRequest` (Type 1)
- **Module**: [`src/message/heartbeat_request.rs`](../../src/message/heartbeat_request.rs) | **Builder**: `HeartbeatRequestBuilder` (`.build() -> Result<_, PfcpError>`, `.marshal() -> Result<Vec<u8>, PfcpError>`)
- **Fields**: `recovery_time_stamp` (M), `source_ip_address` (O), `ies`

### `HeartbeatResponse` (Type 2)
- **Module**: [`src/message/heartbeat_response.rs`](../../src/message/heartbeat_response.rs) | **Builder**: `HeartbeatResponseBuilder` (`.build() -> Result<_, PfcpError>`, `.marshal() -> Result<Vec<u8>, PfcpError>`)
- **Fields**: `recovery_time_stamp` (M), `ies`

---

## 2. PFD Management Messages

### `PfdManagementRequest` (Type 3)
- **Module**: [`src/message/pfd_management_request.rs`](../../src/message/pfd_management_request.rs) | **Builder**: `PfdManagementRequestBuilder` (`.build()`, `.marshal()`)
- **Fields**: `application_ids_pfds` (C/multiple), `node_id` (O), `ies`

### `PfdManagementResponse` (Type 4)
- **Module**: [`src/message/pfd_management_response.rs`](../../src/message/pfd_management_response.rs) | **Builder**: `PfdManagementResponseBuilder` (`.build() -> Result<_, PfcpError>`, `.marshal() -> Result<Vec<u8>, PfcpError>`)
- **Fields**: `cause` (M), `offending_ie` (C), `node_id` (O), `ies`

---

## 3. Association Management Messages

### `AssociationSetupRequest` (Type 5)
- **Module**: [`src/message/association_setup_request.rs`](../../src/message/association_setup_request.rs) | **Builder**: `AssociationSetupRequestBuilder` (`.build() -> Result<_, PfcpError>`, `.marshal() -> Result<Vec<u8>, PfcpError>`)
- **Fields**: `node_id` (M), `recovery_time_stamp` (M), `up_function_features` / `cp_function_features`, `user_plane_ip_resource_information`, `alternative_smf_ip_address`, `smf_set_id`, `pfcpasreq_flags`, `clock_drift_control_information`, `ue_ip_address_pool_information`, `gtpu_path_qos_control_information`, `nf_instance_id`, `pfcp_association_release_request`, `ies`

### `AssociationSetupResponse` (Type 6)
- **Module**: [`src/message/association_setup_response.rs`](../../src/message/association_setup_response.rs) | **Builder**: `AssociationSetupResponseBuilder` (`.build() -> Result<_, PfcpError>`, `.marshal() -> Result<Vec<u8>, PfcpError>`)
- **Fields**: `node_id` (M), `cause` (M), `recovery_time_stamp` (M in spec; `Option<Ie>` in current struct), `up_function_features`, `cp_function_features`, `user_plane_ip_resource_information`, `alternative_smf_ip_address`, `smf_set_id`, `pfcpasrsp_flags`, `clock_drift_control_information`, `ue_ip_address_pool_information`, `gtpu_path_qos_control_information`, `ies`

### `AssociationUpdateRequest` (Type 7)
- **Module**: [`src/message/association_update_request.rs`](../../src/message/association_update_request.rs) | **Builder**: `AssociationUpdateRequestBuilder` (`.build() -> Result<_, PfcpError>`, `.marshal() -> Result<Vec<u8>, PfcpError>`)
- **Fields**: `node_id` (M), `up_function_features`, `cp_function_features`, `pfcp_association_release_request`, `graceful_release_period`, `user_plane_ip_resource_information`, `pfcpau_req_flags`, `alternative_smf_ip_address`, `smf_set_id`, `clock_drift_control_information`, `ue_ip_address_pool_information`, `gtpu_path_qos_control_information`, `ies`

### `AssociationUpdateResponse` (Type 8)
- **Module**: [`src/message/association_update_response.rs`](../../src/message/association_update_response.rs) | **Builder**: `AssociationUpdateResponseBuilder` (`.build() -> Result<_, PfcpError>`, `.marshal() -> Result<Vec<u8>, PfcpError>`)
- **Fields**: `node_id` (M), `cause` (M), `up_function_features`, `cp_function_features`, `ies`

### `AssociationReleaseRequest` (Type 9)
- **Module**: [`src/message/association_release_request.rs`](../../src/message/association_release_request.rs) | **Builder**: `AssociationReleaseRequestBuilder` (`.build() -> Result<_, PfcpError>`, `.marshal() -> Result<Vec<u8>, PfcpError>`)
- **Fields**: `node_id` (M), `ies`

### `AssociationReleaseResponse` (Type 10)
- **Module**: [`src/message/association_release_response.rs`](../../src/message/association_release_response.rs) | **Builder**: `AssociationReleaseResponseBuilder` (`.build() -> Result<_, PfcpError>`, `.marshal() -> Result<Vec<u8>, PfcpError>`)
- **Fields**: `node_id` (M), `cause` (M), `ies`

---

## 4. Version & Error Management

### `VersionNotSupportedResponse` (Type 11)
- **Module**: [`src/message/version_not_supported_response.rs`](../../src/message/version_not_supported_response.rs) | **Builder**: `VersionNotSupportedResponseBuilder` (`.build()`, `.marshal()`)
- **Fields**: `ies` (header echoes unsupported version notice)

---

## 5. Node Reporting Messages

### `NodeReportRequest` (Type 12)
- **Module**: [`src/message/node_report_request.rs`](../../src/message/node_report_request.rs) | **Builder**: `NodeReportRequestBuilder` (`.build() -> Result<_, PfcpError>`, `.marshal() -> Result<Vec<u8>, PfcpError>`)
- **Fields**: `node_id` (M), `node_report_type` (M), `user_plane_path_failure_report` (C), `user_plane_path_recovery_report` (C), `clock_drift_report` (C), `gtpu_path_qos_report` (C), `ies`

### `NodeReportResponse` (Type 13)
- **Module**: [`src/message/node_report_response.rs`](../../src/message/node_report_response.rs) | **Builder**: `NodeReportResponseBuilder` (`.build() -> Result<_, PfcpError>`, `.marshal() -> Result<Vec<u8>, PfcpError>`)
- **Fields**: `node_id` (M), `cause` (M), `offending_ie` (C), `ies`

---

## 6. Session Set Management Messages

### `SessionSetDeletionRequest` (Type 14)
- **Module**: [`src/message/session_set_deletion_request.rs`](../../src/message/session_set_deletion_request.rs) | **Builder**: `SessionSetDeletionRequestBuilder` (`.build() -> Result<_, PfcpError>`, `.marshal() -> Result<Vec<u8>, PfcpError>`)
- **Fields**: `node_id` (M), `sgw_c_fq_csid`, `pgw_c_fq_csid`, `sgw_u_fq_csid`, `pgw_u_fq_csid`, `twan_fq_csid`, `epdg_fq_csid`, `mme_fq_csid`, `ies`

### `SessionSetDeletionResponse` (Type 15)
- **Module**: [`src/message/session_set_deletion_response.rs`](../../src/message/session_set_deletion_response.rs) | **Builder**: `SessionSetDeletionResponseBuilder` (`.build() -> Result<_, PfcpError>`, `.marshal() -> Result<Vec<u8>, PfcpError>`)
- **Fields**: `node_id` (M), `cause` (M), `offending_ie` (C), `ies`

### `SessionSetModificationRequest` (Type 16)
- **Module**: [`src/message/session_set_modification_request.rs`](../../src/message/session_set_modification_request.rs) | **Builder**: `SessionSetModificationRequestBuilder` (`.build() -> Result<_, PfcpError>`, `.marshal() -> Result<Vec<u8>, PfcpError>`)
- **Fields**: `node_id` (M), `session_change_infos` (`PfcpSessionChangeInfo`, M/multiple — wraps `AlternativeSmfIpAddress`, FQ-CSIDs, `GroupId`, `CpIpAddress`), `ies`

### `SessionSetModificationResponse` (Type 17)
- **Module**: [`src/message/session_set_modification_response.rs`](../../src/message/session_set_modification_response.rs) | **Builder**: `SessionSetModificationResponseBuilder` (`.build() -> Result<_, PfcpError>`, `.marshal() -> Result<Vec<u8>, PfcpError>`)
- **Fields**: `node_id` (M), `cause` (M), `offending_ie` (C), `ies`
- **Convenience**: `SessionSetModificationResponse::success(...)`, `reject(...)`, `reject_with_offending_ie(...)`

---

## 7. Session Management Messages (With SEID)

### `SessionEstablishmentRequest` (Type 50)
- **Module**: [`src/message/session_establishment_request.rs`](../../src/message/session_establishment_request.rs) | **Builder**: `SessionEstablishmentRequestBuilder` (`.build() -> Result<_, PfcpError>`, `.marshal() -> Result<Vec<u8>, PfcpError>`)
- **Key IEs**: `node_id` (M), `fseid` (M), `create_pdrs` (M/multiple), `create_fars` (M/multiple), `create_urrs`, `create_qers`, `create_bars`, `create_traffic_endpoints`, `pdn_type`, `user_id`, `s_nssai`, `trace_information`, `recovery_time_stamp`, `ies`

### `SessionEstablishmentResponse` (Type 51)
- **Module**: [`src/message/session_establishment_response.rs`](../../src/message/session_establishment_response.rs) | **Builder**: `SessionEstablishmentResponseBuilder` (`.build() -> Result<_, PfcpError>`, `.marshal() -> Result<Vec<u8>, PfcpError>`)
- **Convenience**: `SessionEstablishmentResponseBuilder::accepted(seid, seq)`
- **Key IEs**: `node_id` (M), `cause` (M), `fseid` (C), `created_pdrs` (C/multiple), `offending_ie` (C), `failed_rule_id` (C), `partial_failure_information` (C), `created_traffic_endpoints` (C), `load_control_information` (O), `overload_control_information` (O), `fq_csids`, `created_bridge_info_for_tsc`, `atsss_control_parameters`, `rds_configuration_information`, `created_l2tp_session`, `mbs_session_n4mb_information`, `mbs_session_n4_information`, `tl_containers`, `ies`

### `SessionModificationRequest` (Type 52)
- **Module**: [`src/message/session_modification_request.rs`](../../src/message/session_modification_request.rs) | **Builder**: `SessionModificationRequestBuilder` (`.build()`, `.marshal()`)
- **Key IEs**: `fseid` (C), `remove_pdrs`, `remove_fars`, `remove_urrs`, `remove_qers`, `remove_bars`, `remove_traffic_endpoints`, `create_pdrs`, `create_fars`, `create_urrs`, `create_qers`, `create_bars`, `create_traffic_endpoints`, `update_pdrs`, `update_fars`, `update_urrs`, `update_qers`, `update_bars`, `update_traffic_endpoints`, `pfcpsmreq_flags`, `query_urrs`, `node_id`, `ies`

### `SessionModificationResponse` (Type 53)
- **Module**: [`src/message/session_modification_response.rs`](../../src/message/session_modification_response.rs) | **Builder**: `SessionModificationResponseBuilder` (`.build() -> Result<_, PfcpError>`, `.marshal() -> Result<Vec<u8>, PfcpError>`)
- **Key IEs**: `cause` (M), `offending_ie` (C), `created_pdrs` (C), `updated_pdrs` (C), `usage_reports` (C), `failed_rule_id` (C), `partial_failure_information` (C), `additional_usage_reports_information` (C), `created_traffic_endpoints` (C), `load_control_information` (O), `overload_control_information` (O), `tsc_management_information`, `atsss_control_parameters`, `packet_rate_status_reports`, `mbs_session_n4_information`, `ies`

### `SessionDeletionRequest` (Type 54)
- **Module**: [`src/message/session_deletion_request.rs`](../../src/message/session_deletion_request.rs) | **Builder**: `SessionDeletionRequestBuilder` (`.build()`, `.marshal()`)
- **Fields**: `tl_container` (C/multiple), `node_id` (C), `cp_fseid` (C), `ies`

### `SessionDeletionResponse` (Type 55)
- **Module**: [`src/message/session_deletion_response.rs`](../../src/message/session_deletion_response.rs) | **Builder**: `SessionDeletionResponseBuilder` (`.build() -> Result<_, PfcpError>`, `.marshal() -> Result<Vec<u8>, PfcpError>`)
- **Fields**: `cause` (M), `offending_ie` (C), `load_control_information` (O), `overload_control_information` (O), `usage_reports` (C), `additional_usage_reports_information` (C), `packet_rate_status_reports` (C), `mbs_session_n4_information` (C), `tl_container` (C), `ies`

### `SessionReportRequest` (Type 56)
- **Module**: [`src/message/session_report_request.rs`](../../src/message/session_report_request.rs) | **Builder**: `SessionReportRequestBuilder` (`.build()`, `.marshal()`)
- **Fields**: `report_type` (M), `downlink_data_report` (C), `usage_reports` (C), `error_indication_report` (C), `load_control_information` (O), `overload_control_information` (O), `additional_usage_reports_information` (C), `pfcpsrreq_flags` (C), `old_cp_fseid` (C), `packet_rate_status_reports` (C), `tsc_management_information` (C), `session_report` (C), `ies`

### `SessionReportResponse` (Type 57)
- **Module**: [`src/message/session_report_response.rs`](../../src/message/session_report_response.rs) | **Builder**: `SessionReportResponseBuilder` (`.build() -> Result<_, PfcpError>`, `.marshal() -> Result<Vec<u8>, PfcpError>`)
- **Convenience**: `SessionReportResponseBuilder::accepted(seid, seq)`
- **Fields**: `cause` (M), `offending_ie` (C), `update_bar` (C), `pfcpsrrsp_flags` (C), `cp_fseid` (C), `n4u_fteid` (C), `alternative_smf_ip_address` (C), `pgw_c_smf_fq_csid` (C), `group_id` (C), `node_id` (C), `ies`

---

## Parsing & Display

- **Header dispatch**: `rs_pfcp::message::parse(data: &[u8]) -> Result<Box<dyn Message>, PfcpError>` inspects `MsgType` and returns `Box<dyn Message>` (falling back to generic handling for `MsgType::Unknown`).
- **Display**: `MessageDisplay` (`to_yaml()`, `to_json()`, `to_json_pretty()`) is available under `#[cfg(feature = "display")]` (enabled by default).
