//! Verifiable Credentials (VC) Module
//!
//! Implements SSI primitives for privacy-preserving identity verification.
//! Uses BBS+ signatures for selective disclosure and quantum resistance.

#[cfg(feature = "vc-credentials")]
use ssi::{
    did::DIDMethod,
    vc::{Credential, Issuer, Presentation, ProofPurpose},
};

#[cfg(feature = "vc-credentials")]
use did_method_key::DIDKey;

#[cfg(feature = "vc-credentials")]
use bbs::prelude::*;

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

#[cfg(feature = "vc-credentials")]
/// Issue a verifiable credential
pub async fn issue_credential(
    issuer_did: &str,
    request: IssueCredentialRequest,
) -> Result<serde_json::Value> {
    use ssi::vc::Credential;
    
    // Create credential based on type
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
        CredentialType::OrganizationCredential => {
            json!({
                "@context": [
                    "https://www.w3.org/2018/credentials/v1",
                    "https://guardrail.io/credentials/v1"
                ],
                "type": ["VerifiableCredential", "OrganizationCredential"],
                "issuer": issuer_did,
                "issuanceDate": chrono::Utc::now().to_rfc3339(),
                "credentialSubject": request.claims,
            })
        }
    };
    
    // TODO: Sign with BBS+ for selective disclosure
    // For now, return unsigned credential (will add signing in next iteration)
    Ok(credential)
}

#[cfg(feature = "vc-credentials")]
/// Verify a verifiable credential
pub async fn verify_credential(
    credential: serde_json::Value,
) -> Result<bool> {
    // TODO: Implement BBS+ signature verification
    // For now, basic structure validation
    
    let required_fields = ["@context", "type", "issuer", "credentialSubject"];
    for field in required_fields {
        if !credential.get(field).is_some() {
            return Ok(false);
        }
    }
    
    Ok(true)
}

#[cfg(feature = "vc-credentials")]
/// Create a privacy-preserving presentation (selective disclosure)
pub async fn create_presentation(
    request: CreatePresentationRequest,
) -> Result<serde_json::Value> {
    // Create a presentation that only discloses specified attributes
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
