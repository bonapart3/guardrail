//! Verifiable Credentials (VC) Module
//!
//! BBS+ Verifiable Credentials for privacy-preserving KYC: selective disclosure
//! ("prove age >=18 and KYC tier >=2 without revealing DOB or name"). Integrates
//! with policy engine via proof-verified attributes for Rego input.
#![allow(dead_code)]
#![allow(clippy::enum_variant_names)]

#[cfg(feature = "vc-credentials")]
use anyhow::Context;
use anyhow::Result;
use serde::{Deserialize, Serialize};
#[cfg(feature = "vc-credentials")]
use serde_json::{json, Value};

#[cfg(feature = "vc-credentials")]
use bbs::prelude::{
    DeterministicPublicKey, HashElem, HiddenMessage, KeyGenOption, ProofMessage, ProofNonce,
    Prover, PublicKey, SecretKey, Signature, SignatureMessage, SignatureProof,
    ToVariableLengthBytes, Verifier,
};
#[cfg(feature = "vc-credentials")]
use std::collections::HashSet;
#[cfg(feature = "vc-credentials")]
use std::convert::TryFrom;

#[cfg(feature = "vc-credentials")]
const BBS_SIGNATURE_PROOF_TYPE: &str = "BbsBlsSignature2020";
#[cfg(feature = "vc-credentials")]
const BBS_PRESENTATION_PROOF_TYPE: &str = "BbsBlsSignatureProof2020";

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
#[derive(Debug, Clone, Serialize, Deserialize)]
struct BbsCredentialProof {
    #[serde(rename = "type")]
    proof_type: String,
    created: String,
    #[serde(rename = "proofPurpose")]
    proof_purpose: String,
    #[serde(rename = "verificationMethod")]
    verification_method: String,
    #[serde(rename = "proofValue")]
    proof_value: String,
    #[serde(default, rename = "publicKey")]
    public_key: String,
    #[serde(default, rename = "messageSchema")]
    message_schema: Vec<String>,
}

#[cfg(feature = "vc-credentials")]
#[derive(Debug, Clone, Serialize, Deserialize)]
struct BbsPresentationProof {
    #[serde(rename = "type")]
    proof_type: String,
    #[serde(rename = "credentialIndex")]
    credential_index: usize,
    #[serde(rename = "verificationMethod")]
    verification_method: String,
    #[serde(rename = "publicKey")]
    public_key: String,
    #[serde(rename = "messageSchema")]
    message_schema: Vec<String>,
    #[serde(rename = "revealedIndices")]
    revealed_indices: Vec<usize>,
    #[serde(rename = "revealedPaths")]
    revealed_paths: Vec<String>,
    #[serde(rename = "signatureProof")]
    signature_proof: String,
    challenge: String,
    created: String,
}

#[cfg(feature = "vc-credentials")]
fn canonical_json(value: &Value) -> String {
    match value {
        Value::Null => "null".to_string(),
        Value::Bool(v) => {
            if *v {
                "true".to_string()
            } else {
                "false".to_string()
            }
        }
        Value::Number(v) => v.to_string(),
        Value::String(v) => serde_json::to_string(v).unwrap_or_else(|_| "\"\"".to_string()),
        Value::Array(values) => {
            let inner = values
                .iter()
                .map(canonical_json)
                .collect::<Vec<_>>()
                .join(",");
            format!("[{}]", inner)
        }
        Value::Object(map) => {
            let mut keys = map.keys().cloned().collect::<Vec<_>>();
            keys.sort();
            let inner = keys
                .iter()
                .map(|k| {
                    let key = serde_json::to_string(k).unwrap_or_else(|_| "\"\"".to_string());
                    let val = canonical_json(&map[k]);
                    format!("{}:{}", key, val)
                })
                .collect::<Vec<_>>()
                .join(",");
            format!("{{{}}}", inner)
        }
    }
}

#[cfg(feature = "vc-credentials")]
fn get_value_at_path<'a>(root: &'a Value, path: &str) -> Option<&'a Value> {
    let mut current = root;
    for part in path.split('.') {
        current = current.get(part)?;
    }
    Some(current)
}

#[cfg(feature = "vc-credentials")]
fn message_for_claim(path: &str, value: &Value) -> SignatureMessage {
    let payload = format!("{}={}", path, canonical_json(value));
    SignatureMessage::hash(payload.as_bytes())
}

#[cfg(feature = "vc-credentials")]
fn build_message_schema(credential: &Value) -> Result<Vec<String>> {
    let subject = credential
        .get("credentialSubject")
        .and_then(Value::as_object)
        .context("credentialSubject must be an object")?;

    let mut schema = Vec::new();

    if credential.get("issuer").is_some() {
        schema.push("issuer".to_string());
    }
    if credential.get("issuanceDate").is_some() {
        schema.push("issuanceDate".to_string());
    }
    if credential.get("type").is_some() {
        schema.push("type".to_string());
    }
    if subject.contains_key("id") {
        schema.push("credentialSubject.id".to_string());
    }

    let mut subject_keys = subject
        .keys()
        .filter(|k| k.as_str() != "id")
        .cloned()
        .collect::<Vec<_>>();
    subject_keys.sort();
    for key in subject_keys {
        schema.push(format!("credentialSubject.{}", key));
    }

    if schema.is_empty() {
        anyhow::bail!("Credential has no signable claims");
    }

    Ok(schema)
}

#[cfg(feature = "vc-credentials")]
fn build_messages_from_schema(
    credential: &Value,
    schema: &[String],
) -> Result<Vec<SignatureMessage>> {
    schema
        .iter()
        .map(|path| {
            let value = get_value_at_path(credential, path)
                .with_context(|| format!("Credential missing claim for path '{}'", path))?;
            Ok(message_for_claim(path, value))
        })
        .collect()
}

#[cfg(feature = "vc-credentials")]
fn load_issuer_secret_key(issuer_did: &str) -> Result<SecretKey> {
    if let Ok(secret_hex) = std::env::var("VC_BBS_ISSUER_SECRET_HEX") {
        let secret_hex = secret_hex.trim();
        let bytes = hex::decode(secret_hex).context("VC_BBS_ISSUER_SECRET_HEX must be hex")?;
        return SecretKey::try_from(bytes.as_slice())
            .map_err(|e| anyhow::anyhow!("Invalid VC_BBS_ISSUER_SECRET_HEX: {}", e));
    }

    if let Ok(seed) = std::env::var("VC_BBS_ISSUER_SEED") {
        return Ok(SecretKey::hash(seed.as_bytes()));
    }

    // Dev-safe fallback when no explicit key material is configured.
    Ok(SecretKey::hash(issuer_did.as_bytes()))
}

#[cfg(feature = "vc-credentials")]
fn derive_public_key(secret: &SecretKey, message_count: usize) -> Result<PublicKey> {
    let (dpk, _) = DeterministicPublicKey::new(Some(KeyGenOption::FromSecretKey(secret.clone())));
    dpk.to_public_key(message_count)
        .map_err(|e| anyhow::anyhow!("Failed to derive BBS public key: {}", e))
}

#[cfg(feature = "vc-credentials")]
fn parse_bbs_proof(credential: &Value) -> Result<BbsCredentialProof> {
    let proof_value = credential
        .get("proof")
        .cloned()
        .context("Credential missing proof")?;
    let proof: BbsCredentialProof = serde_json::from_value(proof_value)
        .context("Credential proof is not valid BBS proof object")?;
    Ok(proof)
}

#[cfg(feature = "vc-credentials")]
fn decode_or_derive_public_key(
    proof: &BbsCredentialProof,
    issuer_did: &str,
    message_count: usize,
) -> Result<PublicKey> {
    if !proof.public_key.is_empty() {
        let bytes = hex::decode(&proof.public_key).context("proof.publicKey must be hex")?;
        return PublicKey::try_from(bytes.as_slice())
            .map_err(|e| anyhow::anyhow!("Invalid BBS public key: {}", e));
    }

    let secret = load_issuer_secret_key(issuer_did)?;
    derive_public_key(&secret, message_count)
}

#[cfg(feature = "vc-credentials")]
fn is_disclosed_path(path: &str, disclosed: &HashSet<String>) -> bool {
    if disclosed.contains(path) {
        return true;
    }

    if let Some(rest) = path.strip_prefix("credentialSubject.") {
        return disclosed.contains(rest);
    }

    false
}

#[cfg(feature = "vc-credentials")]
fn filter_credential_for_disclosure(credential: &Value, revealed_paths: &[String]) -> Value {
    let mut filtered_subject = serde_json::Map::new();
    let revealed = revealed_paths.iter().cloned().collect::<HashSet<_>>();

    if let Some(subject) = credential
        .get("credentialSubject")
        .and_then(Value::as_object)
    {
        for path in revealed_paths {
            if let Some(key) = path.strip_prefix("credentialSubject.") {
                if let Some(v) = subject.get(key) {
                    filtered_subject.insert(key.to_string(), v.clone());
                }
            }
        }

        if revealed.contains("credentialSubject.id") {
            if let Some(id) = subject.get("id") {
                filtered_subject.insert("id".to_string(), id.clone());
            }
        }
    }

    json!({
        "@context": credential
            .get("@context")
            .cloned()
            .unwrap_or_else(|| json!(["https://www.w3.org/2018/credentials/v1"])),
        "type": credential
            .get("type")
            .cloned()
            .unwrap_or_else(|| json!(["VerifiableCredential"])),
        "issuer": credential.get("issuer").cloned().unwrap_or(Value::Null),
        "issuanceDate": credential
            .get("issuanceDate")
            .cloned()
            .unwrap_or(Value::Null),
        "credentialSubject": Value::Object(filtered_subject),
    })
}

#[cfg(feature = "vc-credentials")]
/// Issue a verifiable credential with BBS+ proof for selective disclosure.
pub async fn issue_credential(
    issuer_did: &str,
    request: IssueCredentialRequest,
) -> Result<serde_json::Value> {
    let credential = match request.credential_type {
        CredentialType::KycCredential => {
            let subject: KycCredentialSubject =
                serde_json::from_value(request.claims).context("Invalid KYC credential claims")?;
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
            let subject: RoleCredentialSubject =
                serde_json::from_value(request.claims).context("Invalid role credential claims")?;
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
    credential: &serde_json::Value,
    issuer_did: &str,
) -> Result<serde_json::Value> {
    let schema = build_message_schema(credential)?;
    let messages = build_messages_from_schema(credential, &schema)?;

    let secret = load_issuer_secret_key(issuer_did)?;
    let public_key = derive_public_key(&secret, messages.len())?;

    let signature = Signature::new(&messages, &secret, &public_key)
        .map_err(|e| anyhow::anyhow!("BBS signature generation failed: {}", e))?;

    Ok(json!({
        "type": BBS_SIGNATURE_PROOF_TYPE,
        "created": chrono::Utc::now().to_rfc3339(),
        "proofPurpose": "assertionMethod",
        "verificationMethod": issuer_did,
        "proofValue": hex::encode(signature.to_bytes_compressed_form()),
        "publicKey": hex::encode(public_key.to_bytes_compressed_form()),
        "messageSchema": schema,
    }))
}

#[cfg(feature = "vc-credentials")]
/// Verify a verifiable credential (structure + BBS+ proof).
pub async fn verify_credential(credential: serde_json::Value) -> Result<bool> {
    for field in ["@context", "type", "issuer", "credentialSubject", "proof"] {
        if credential.get(field).is_none() {
            return Ok(false);
        }
    }

    let proof = match parse_bbs_proof(&credential) {
        Ok(p) => p,
        Err(_) => return Ok(false),
    };

    if proof.proof_type != BBS_SIGNATURE_PROOF_TYPE {
        return Ok(false);
    }

    let issuer = match credential.get("issuer").and_then(Value::as_str) {
        Some(v) => v,
        None => return Ok(false),
    };

    if !proof.verification_method.is_empty() && proof.verification_method != issuer {
        return Ok(false);
    }

    let schema = if proof.message_schema.is_empty() {
        build_message_schema(&credential)?
    } else {
        proof.message_schema.clone()
    };

    let messages = build_messages_from_schema(&credential, &schema)?;

    let signature_bytes = match hex::decode(&proof.proof_value) {
        Ok(v) => v,
        Err(_) => return Ok(false),
    };
    let signature = match Signature::try_from(signature_bytes.as_slice()) {
        Ok(v) => v,
        Err(_) => return Ok(false),
    };

    let public_key = match decode_or_derive_public_key(&proof, issuer, messages.len()) {
        Ok(v) => v,
        Err(_) => return Ok(false),
    };

    if public_key.message_count() != messages.len() {
        return Ok(false);
    }

    let valid = signature.verify(&messages, &public_key).unwrap_or(false);
    Ok(valid)
}

#[cfg(feature = "vc-credentials")]
/// Create a privacy-preserving presentation (BBS+ selective disclosure).
pub async fn create_presentation(request: CreatePresentationRequest) -> Result<serde_json::Value> {
    let disclosed = request
        .disclosed_attributes
        .iter()
        .cloned()
        .collect::<HashSet<_>>();

    let mut redacted_credentials = Vec::with_capacity(request.credentials.len());
    let mut bbs_proofs = Vec::with_capacity(request.credentials.len());

    for (credential_index, credential) in request.credentials.iter().enumerate() {
        if !verify_credential(credential.clone()).await? {
            anyhow::bail!("Credential {} failed BBS verification", credential_index);
        }

        let base_proof = parse_bbs_proof(credential)?;
        let message_schema = if base_proof.message_schema.is_empty() {
            build_message_schema(credential)?
        } else {
            base_proof.message_schema.clone()
        };
        let messages = build_messages_from_schema(credential, &message_schema)?;

        let signature_bytes =
            hex::decode(&base_proof.proof_value).context("Credential proofValue must be hex")?;
        let signature = Signature::try_from(signature_bytes.as_slice())
            .map_err(|e| anyhow::anyhow!("Invalid credential signature: {}", e))?;

        let issuer = credential
            .get("issuer")
            .and_then(Value::as_str)
            .context("Credential missing issuer")?;
        let public_key = decode_or_derive_public_key(&base_proof, issuer, messages.len())?;

        let mut revealed_indices = Vec::new();
        let mut revealed_paths = Vec::new();

        for (idx, path) in message_schema.iter().enumerate() {
            if is_disclosed_path(path, &disclosed) {
                revealed_indices.push(idx);
                revealed_paths.push(path.clone());
            }
        }

        let proof_request = Verifier::new_proof_request(&revealed_indices, &public_key)
            .map_err(|e| anyhow::anyhow!("Invalid proof request: {}", e))?;

        let proof_messages = messages
            .iter()
            .enumerate()
            .map(|(idx, msg)| {
                if revealed_indices.contains(&idx) {
                    ProofMessage::Revealed(*msg)
                } else {
                    ProofMessage::Hidden(HiddenMessage::ProofSpecificBlinding(*msg))
                }
            })
            .collect::<Vec<_>>();

        let pok = Prover::commit_signature_pok(&proof_request, &proof_messages, &signature)
            .map_err(|e| anyhow::anyhow!("Failed to commit signature PoK: {}", e))?;

        let nonce = ProofNonce::hash(request.challenge.as_bytes());
        let challenge = Prover::create_challenge_hash(std::slice::from_ref(&pok), None, &nonce)
            .map_err(|e| anyhow::anyhow!("Failed to create PoK challenge: {}", e))?;

        let signature_proof = Prover::generate_signature_pok(pok, &challenge)
            .map_err(|e| anyhow::anyhow!("Failed to generate signature proof: {}", e))?;

        redacted_credentials.push(filter_credential_for_disclosure(
            credential,
            &revealed_paths,
        ));

        let package = BbsPresentationProof {
            proof_type: BBS_PRESENTATION_PROOF_TYPE.to_string(),
            credential_index,
            verification_method: base_proof.verification_method,
            public_key: hex::encode(public_key.to_bytes_compressed_form()),
            message_schema,
            revealed_indices,
            revealed_paths,
            signature_proof: hex::encode(signature_proof.to_bytes_compressed_form()),
            challenge: request.challenge.clone(),
            created: chrono::Utc::now().to_rfc3339(),
        };

        bbs_proofs.push(serde_json::to_value(package)?);
    }

    Ok(json!({
        "@context": [
            "https://www.w3.org/2018/credentials/v1",
            "https://guardrail.io/credentials/v1"
        ],
        "type": ["VerifiablePresentation"],
        "verifiableCredential": redacted_credentials,
        "bbsProofs": bbs_proofs,
        "proof": {
            "type": BBS_PRESENTATION_PROOF_TYPE,
            "created": chrono::Utc::now().to_rfc3339(),
            "proofPurpose": "authentication",
            "challenge": request.challenge,
            "selectiveDisclosure": true,
        }
    }))
}

#[cfg(feature = "vc-credentials")]
/// Verify a privacy-preserving BBS presentation containing selective-disclosure proofs.
pub fn verify_presentation(presentation: &serde_json::Value) -> Result<bool> {
    let vcs = match presentation
        .get("verifiableCredential")
        .and_then(Value::as_array)
    {
        Some(v) => v,
        None => return Ok(false),
    };
    let proofs = match presentation.get("bbsProofs").and_then(Value::as_array) {
        Some(v) => v,
        None => return Ok(false),
    };

    if vcs.len() != proofs.len() {
        return Ok(false);
    }

    for (idx, (vc, raw_proof)) in vcs.iter().zip(proofs.iter()).enumerate() {
        let proof: BbsPresentationProof = match serde_json::from_value(raw_proof.clone()) {
            Ok(p) => p,
            Err(_) => return Ok(false),
        };

        if proof.proof_type != BBS_PRESENTATION_PROOF_TYPE || proof.credential_index != idx {
            return Ok(false);
        }

        if proof.revealed_indices.len() != proof.revealed_paths.len() {
            return Ok(false);
        }

        let public_key_bytes = match hex::decode(&proof.public_key) {
            Ok(v) => v,
            Err(_) => return Ok(false),
        };
        let public_key = match PublicKey::try_from(public_key_bytes.as_slice()) {
            Ok(v) => v,
            Err(_) => return Ok(false),
        };

        let signature_proof_bytes = match hex::decode(&proof.signature_proof) {
            Ok(v) => v,
            Err(_) => return Ok(false),
        };
        let signature_proof = match SignatureProof::try_from(signature_proof_bytes.as_slice()) {
            Ok(v) => v,
            Err(_) => return Ok(false),
        };

        let proof_request = match Verifier::new_proof_request(&proof.revealed_indices, &public_key)
        {
            Ok(v) => v,
            Err(_) => return Ok(false),
        };

        let nonce = ProofNonce::hash(proof.challenge.as_bytes());
        if Verifier::verify_signature_pok(&proof_request, &signature_proof, &nonce).is_err() {
            return Ok(false);
        }

        if !proof.verification_method.is_empty() {
            let issuer = vc.get("issuer").and_then(Value::as_str).unwrap_or_default();
            if issuer != proof.verification_method {
                return Ok(false);
            }
        }

        for (revealed_idx, path) in proof
            .revealed_indices
            .iter()
            .zip(proof.revealed_paths.iter())
        {
            if proof.message_schema.get(*revealed_idx) != Some(path) {
                return Ok(false);
            }

            let value = match get_value_at_path(vc, path) {
                Some(v) => v,
                None => return Ok(false),
            };

            let expected = message_for_claim(path, value);
            let actual = match signature_proof.revealed_messages.get(revealed_idx) {
                Some(v) => v,
                None => return Ok(false),
            };

            if expected != *actual {
                return Ok(false);
            }
        }
    }

    Ok(true)
}

#[cfg(feature = "vc-credentials")]
/// Extract policy-ready attributes from a verified presentation (for Rego input).
/// Call after verifying the presentation; returns only disclosed/verified claims.
pub fn presentation_to_policy_attributes(
    presentation: &serde_json::Value,
) -> Result<PolicyAttributes> {
    let mut attrs = PolicyAttributes {
        kyc_level: None,
        age_verified: None,
        roles: vec![],
        extra: json!({}),
    };

    let vcs = presentation
        .get("verifiableCredential")
        .and_then(|v| v.as_array())
        .map_or(&[][..], |v| v.as_slice());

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
            if let Some(age_verified) = subj.get("age_verified").and_then(|v| v.as_bool()) {
                attrs.age_verified = Some(age_verified);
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
pub async fn verify_credential(_credential: serde_json::Value) -> Result<bool> {
    anyhow::bail!("VC credentials feature not enabled")
}

#[cfg(not(feature = "vc-credentials"))]
/// Stub implementation when VC feature is disabled
pub async fn create_presentation(_request: CreatePresentationRequest) -> Result<serde_json::Value> {
    anyhow::bail!("VC credentials feature not enabled")
}

#[cfg(not(feature = "vc-credentials"))]
/// Stub when VC feature is disabled
pub fn presentation_to_policy_attributes(
    _presentation: &serde_json::Value,
) -> Result<PolicyAttributes> {
    anyhow::bail!("VC credentials feature not enabled")
}

#[cfg(not(feature = "vc-credentials"))]
/// Stub when VC feature is disabled
pub fn verify_presentation(_presentation: &serde_json::Value) -> Result<bool> {
    anyhow::bail!("VC credentials feature not enabled")
}

#[cfg(test)]
mod tests {
    #[cfg(feature = "vc-credentials")]
    use super::*;

    #[tokio::test]
    #[cfg(feature = "vc-credentials")]
    async fn test_issue_and_verify_kyc_credential() {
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

        let credential = issue_credential("did:key:issuer", request)
            .await
            .expect("issue credential should succeed");

        assert_eq!(credential["type"][1], "KYCCredential");

        let valid = verify_credential(credential)
            .await
            .expect("verify should return result");
        assert!(valid);
    }

    #[tokio::test]
    #[cfg(feature = "vc-credentials")]
    async fn test_selective_disclosure_presentation() {
        let request = IssueCredentialRequest {
            credential_type: CredentialType::RoleCredential,
            subject_did: "did:key:subject".to_string(),
            claims: json!({
                "id": "did:key:subject",
                "role": "risk_officer",
                "granted_at": "2025-01-01T00:00:00Z"
            }),
        };

        let credential = issue_credential("did:key:issuer", request)
            .await
            .expect("issue credential should succeed");

        let presentation = create_presentation(CreatePresentationRequest {
            credentials: vec![credential],
            disclosed_attributes: vec!["role".to_string()],
            challenge: "test-challenge".to_string(),
        })
        .await
        .expect("create presentation should succeed");

        let verified =
            verify_presentation(&presentation).expect("verify presentation should succeed");
        assert!(verified);

        let attrs = presentation_to_policy_attributes(&presentation)
            .expect("extract attributes should succeed");
        assert_eq!(attrs.roles, vec!["risk_officer".to_string()]);
    }
}
