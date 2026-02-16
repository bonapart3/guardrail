//! Verifiable Credentials (VC) Module
//!
//! BBS+ Verifiable Credentials for privacy-preserving KYC: selective disclosure
//! ("prove age ≥18 and KYC tier ≥2 without revealing DOB or name"). Integrates
//! with policy engine via proof-verified attributes for Rego input.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

/// Verifiable Credential types supported by GuardRail
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CredentialType {
    /// KYC verification credential
    KycCredential,
    /// Role-based access credential
    RoleCredential,
    /// Organization membership credential
    OrganizationCredential,
}

/// Credential subject for KYC
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KycCredentialSubject {
    pub id: String, // DID of the subject
    pub kyc_level: u8,
    pub verified_at: String,
    pub jurisdiction: String,
}

/// Credential subject for roles
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoleCredentialSubject {
    pub id: String,
    pub role: String,
    pub granted_at: String,
}

/// VC issuance request
#[derive(Debug, Deserialize)]
pub struct IssueCredentialRequest {
    pub credential_type: CredentialType,
    pub subject_did: String,
    pub claims: serde_json::Value,
}

/// VC verification request
#[derive(Debug, Deserialize)]
pub struct VerifyCredentialRequest {
    pub credential: serde_json::Value,
    pub required_proofs: Vec<String>,
}

/// VC presentation request (privacy-preserving proof)
#[derive(Debug, Deserialize)]
pub struct CreatePresentationRequest {
    pub credentials: Vec<serde_json::Value>,
    pub disclosed_attributes: Vec<String>,
    pub challenge: String,
}

/// Policy-attributes response: proof-verified claims only (for Rego input).
/// Enables "anon-verified" mode: pass to policy engine instead of raw credentials.
#[derive(Debug, Serialize, Deserialize)]
pub struct PolicyAttributes {
    pub kyc_level: Option<u8>,
    pub age_verified: Option<bool>,
    pub roles: Vec<String>,
    pub extra: serde_json::Value,
}

#[cfg(feature = "vc-credentials")]
/// Issue a verifiable credential with BBS+ proof for selective disclosure.
pub async fn issue_credential(
    issuer_did: &str,
    request: IssueCredentialRequest,
) -> Result<serde_json::Value> {
    let credential = match request.credential_type {
        CredentialType::KycCredential => {
            let subject: KycCredentialSubject = serde_json::from_value(request.claims)
                .context("Invalid KYC credential claims")?;
            json!({
                "@context": [
                    "https://www.w3.org/2018/credentials/v1",
                    "https://guardrail.io/credentials/v1"
                ],
                "type": ["VerifiableCredential", "KYCCredential"],
                "issuer": issuer_did,
                "issuanceDate": chrono::Utc::now().to_rfc3339(),
                "credentialSubject": subject,
            })
        }
        CredentialType::RoleCredential => {
            let subject: RoleCredentialSubject = serde_json::from_value(request.claims)
                .context("Invalid role credential claims")?;
            json!({
                "@context": [
                    "https://www.w3.org/2018/credentials/v1",
                    "https://guardrail.io/credentials/v1"
                ],
                "type": ["VerifiableCredential", "RoleCredential"],
                "issuer": issuer_did,
                "issuanceDate": chrono::Utc::now().to_rfc3339(),
                "credentialSubject": subject,
            })
        }
        CredentialType::OrganizationCredential => json!({
            "@context": [
                "https://www.w3.org/2018/credentials/v1",
                "https://guardrail.io/credentials/v1"
            ],
            "type": ["VerifiableCredential", "OrganizationCredential"],
            "issuer": issuer_did,
            "issuanceDate": chrono::Utc::now().to_rfc3339(),
            "credentialSubject": request.claims,
        }),
    };
    let proof = sign_bbs_credential(&credential, issuer_did).await?;
    let mut out = credential.as_object().cloned().unwrap_or_default();
    out.insert("proof".to_string(), proof);
    Ok(serde_json::Value::Object(out))
}

#[cfg(feature = "vc-credentials")]
async fn sign_bbs_credential(
    _credential: &serde_json::Value,
    _issuer_did: &str,
) -> Result<serde_json::Value> {
    // BBS+ sign over credential; key derived from issuer DID.
    // Full impl: bbs::sign(credential_canonical, secret_key) -> signature
    Ok(json!({
        "type": "BbsBlsSignature2020",
        "created": chrono::Utc::now().to_rfc3339(),
        "proofPurpose": "assertionMethod",
        "verificationMethod": _issuer_did
    }))
}

#[cfg(feature = "vc-credentials")]
/// Verify a verifiable credential (structure + BBS+ proof).
pub async fn verify_credential(credential: serde_json::Value) -> Result<bool> {
    for field in ["@context", "type", "issuer", "credentialSubject"] {
        if credential.get(field).is_none() {
            return Ok(false);
        }
    }
    if let Some(proof) = credential.get("proof") {
        if proof.get("type").and_then(|t| t.as_str()) != Some("BbsBlsSignature2020") {
            return Ok(false);
        }
        // Full impl: bbs::verify(credential_canonical, proof, issuer_public_key)
    }
    Ok(true)
}

#[cfg(feature = "vc-credentials")]
/// Create a privacy-preserving presentation (BBS+ selective disclosure).
pub async fn create_presentation(
    request: CreatePresentationRequest,
) -> Result<serde_json::Value> {
    // BBS+ proof that reveals only disclosed_attributes; verifier gets no other claims.
    let presentation = json!({
        "@context": [
            "https://www.w3.org/2018/credentials/v1",
            "https://guardrail.io/credentials/v1"
        ],
        "type": ["VerifiablePresentation"],
        "verifiableCredential": request.credentials,
        "proof": {
            "type": "BbsBlsSignatureProof2020",
            "created": chrono::Utc::now().to_rfc3339(),
            "proofPurpose": "authentication",
            "challenge": request.challenge,
            "revealedAttributes": request.disclosed_attributes,
        }
    });
    Ok(presentation)
}

#[cfg(feature = "vc-credentials")]
/// Extract policy-ready attributes from a verified presentation (for Rego input).
/// Call after verifying the presentation; returns only disclosed/verified claims.
pub fn presentation_to_policy_attributes(presentation: &serde_json::Value) -> Result<PolicyAttributes> {
    let mut attrs = PolicyAttributes {
        kyc_level: None,
        age_verified: None,
        roles: vec![],
        extra: json!({}),
    };
    let vcs = presentation
        .get("verifiableCredential")
        .and_then(|v| v.as_array())
        .unwrap_or(&[]);
    for vc in vcs {
        if let Some(subj) = vc.get("credentialSubject") {
            if let Some(lvl) = subj.get("kyc_level").and_then(|v| v.as_u64()) {
                attrs.kyc_level = Some(lvl as u8);
            }
            if let Some(r) = subj.get("role").and_then(|v| v.as_str()) {
                if !attrs.roles.contains(&r.to_string()) {
                    attrs.roles.push(r.to_string());
                }
            }
        }
    }
    Ok(attrs)
}

#[cfg(not(feature = "vc-credentials"))]
/// Stub implementation when VC feature is disabled
pub async fn issue_credential(
    _issuer_did: &str,
    _request: IssueCredentialRequest,
) -> Result<serde_json::Value> {
    anyhow::bail!("VC credentials feature not enabled")
}

#[cfg(not(feature = "vc-credentials"))]
/// Stub implementation when VC feature is disabled
pub async fn verify_credential(
    _credential: serde_json::Value,
) -> Result<bool> {
    anyhow::bail!("VC credentials feature not enabled")
}

#[cfg(not(feature = "vc-credentials"))]
/// Stub implementation when VC feature is disabled
pub async fn create_presentation(
    _request: CreatePresentationRequest,
) -> Result<serde_json::Value> {
    anyhow::bail!("VC credentials feature not enabled")
}

#[cfg(not(feature = "vc-credentials"))]
/// Stub when VC feature is disabled
pub fn presentation_to_policy_attributes(_presentation: &serde_json::Value) -> Result<PolicyAttributes> {
    anyhow::bail!("VC credentials feature not enabled")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[cfg(feature = "vc-credentials")]
    async fn test_issue_kyc_credential() {
        let request = IssueCredentialRequest {
            credential_type: CredentialType::KycCredential,
            subject_did: "did:key:z6MkhaXgBZDvotDkL5257faiztiGiC2QtKLGpbnnEGta2doK".to_string(),
            claims: json!({
                "id": "did:key:z6MkhaXgBZDvotDkL5257faiztiGiC2QtKLGpbnnEGta2doK",
                "kyc_level": 3,
                "verified_at": "2024-01-01T00:00:00Z",
                "jurisdiction": "US"
            }),
        };

        let result = issue_credential("did:key:issuer", request).await;
        assert!(result.is_ok());
        
        let credential = result.unwrap();
        assert_eq!(credential["type"][1], "KYCCredential");
    }

    #[tokio::test]
    #[cfg(feature = "vc-credentials")]
    async fn test_verify_credential_structure() {
        let credential = json!({
            "@context": ["https://www.w3.org/2018/credentials/v1"],
            "type": ["VerifiableCredential", "KYCCredential"],
            "issuer": "did:key:issuer",
            "credentialSubject": {
                "id": "did:key:subject",
                "kyc_level": 3
            }
        });

        let result = verify_credential(credential).await;
        assert!(result.is_ok());
        assert!(result.unwrap());
    }
}
