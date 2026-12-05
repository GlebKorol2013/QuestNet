use crate::container::{SplitError, contains_zip_token, signing_message, split};
use crate::id::id_from_hash;
use crate::key::{KeyHash, key_hash};
use crate::proto::{Proof, decode_header, decode_signed_data};
use ring::signature::{self, UnparsedPublicKey};
use std::fmt;

/// Extra requirements on top of a valid developer proof.
#[derive(Clone, Copy, Debug, Default)]
pub struct Policy<'a> {
    /// Every one of these keys must have a valid proof.
    pub required_keys: &'a [KeyHash],
    /// At least one of these keys must have a valid proof, if non-empty.
    /// This is how a store's publisher key is checked, e.g.
    /// [`crate::WEBSTORE_PUBLISHER_KEY_HASH`].
    pub any_of: &'a [KeyHash],
}

/// A verified CRX3 file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verified<'a> {
    /// The extension ID.
    pub id: String,
    /// The developer key (DER SubjectPublicKeyInfo) whose hash is the ID.
    pub public_key: &'a [u8],
    /// Compressed `verified_contents`, if the header has them.
    pub verified_contents: Option<&'a [u8]>,
    pub diff: bool,
    pub archive: &'a [u8],
}

/// Mirrors Chromium's `crx_file::VerifierResult` errors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum VerifyError {
    HeaderInvalid,
    /// A proof's key couldn't be used for its algorithm.
    SignatureInitializationFailed,
    /// No proof by the ID key, or a required key's proof is missing.
    RequiredProofMissing,
    SignatureVerificationFailed,
}

impl fmt::Display for VerifyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            VerifyError::HeaderInvalid => "invalid CRX header",
            VerifyError::SignatureInitializationFailed => "unusable key in CRX proof",
            VerifyError::RequiredProofMissing => "required CRX proof missing",
            VerifyError::SignatureVerificationFailed => "CRX signature verification failed",
        })
    }
}

impl std::error::Error for VerifyError {}

impl From<SplitError> for VerifyError {
    fn from(_: SplitError) -> Self {
        VerifyError::HeaderInvalid
    }
}

// Strict DER SPKI decoding. Ring verifies RSA PKCS#1 or P-256 SEC1 key bytes.
fn der_item<'a>(input:&mut &'a [u8],tag:u8)->Result<&'a [u8],VerifyError>{
 let fail=||VerifyError::SignatureInitializationFailed;
 if input.len()<2||input[0]!=tag{return Err(fail())}
 let first=input[1];let mut head=2usize;
 let len=if first<128{first as usize}else{
  let n=(first&0x7f) as usize;
  if n==0||n>4||input.len()<2+n||input[2]==0{return Err(fail())}
  head+=n;let mut len=0usize;
  for b in &input[2..2+n]{len=len.checked_mul(256).and_then(|v|v.checked_add(*b as usize)).ok_or_else(fail)?;}
  if len<128{return Err(fail())}len
 };
 if input.len()<head||len>input.len()-head{return Err(fail())}
 let value=&input[head..head+len];*input=&input[head+len..];Ok(value)
}
fn parse_key<'a>(alg:&'static dyn signature::VerificationAlgorithm,spki:&'a [u8],rsa:bool)->Result<UnparsedPublicKey<&'a [u8]>,VerifyError>{
 let fail=||VerifyError::SignatureInitializationFailed;
 let mut outer=spki;let mut sequence=der_item(&mut outer,0x30)?;if !outer.is_empty(){return Err(fail())}
 let algorithm=der_item(&mut sequence,0x30)?;
 const RSA_ALG:&[u8]=&[0x06,0x09,0x2a,0x86,0x48,0x86,0xf7,0x0d,0x01,0x01,0x01,0x05,0x00];
 const EC_ALG:&[u8]=&[0x06,0x07,0x2a,0x86,0x48,0xce,0x3d,0x02,0x01,0x06,0x08,0x2a,0x86,0x48,0xce,0x3d,0x03,0x01,0x07];
 if algorithm!=if rsa{RSA_ALG}else{EC_ALG}{return Err(fail())}
 let bits=der_item(&mut sequence,0x03)?;if !sequence.is_empty()||bits.first()!=Some(&0){return Err(fail())}
 Ok(UnparsedPublicKey::new(alg,&bits[1..]))
}

/// Verifies a CRX3 file the way Chromium's `crx_file::Verify` does.
///
/// Differences from Chromium: ECDSA proofs must use P-256 (Chromium accepts
/// any curve with SHA-256), and the whole file is in memory.
pub fn verify<'a>(crx: &'a [u8], policy: &Policy<'_>) -> Result<Verified<'a>, VerifyError> {
    let parts = split(crx)?;
    if contains_zip_token(parts.header) {
        return Err(VerifyError::HeaderInvalid);
    }
    let header = decode_header(parts.header).map_err(|_| VerifyError::HeaderInvalid)?;
    let crx_id =
        decode_signed_data(header.signed_header_data).map_err(|_| VerifyError::HeaderInvalid)?;

    let mut developer_key = None;
    let mut missing: Vec<&KeyHash> = policy.required_keys.iter().collect();
    let mut found_any_of = false;
    let mut checks: Vec<(UnparsedPublicKey<&[u8]>, &Proof<'a>)> = Vec::new();

    let proofs = header
        .sha256_with_rsa
        .iter()
        .map(|p| {
            (
                &signature::RSA_PKCS1_1024_8192_SHA256_FOR_LEGACY_USE_ONLY
                    as &'static dyn signature::VerificationAlgorithm,
                p, true,
            )
        })
        .chain(
            header
                .sha256_with_ecdsa
                .iter()
                .map(|p| (&signature::ECDSA_P256_SHA256_ASN1 as _, p, false)),
        );
    for (alg, proof, rsa) in proofs {
        let hash = key_hash(proof.public_key);
        if crx_id.len() == 16 && hash[..16] == *crx_id {
            developer_key = Some(proof.public_key);
        }
        missing.retain(|k| **k != hash);
        found_any_of |= policy.any_of.contains(&hash);
        checks.push((parse_key(alg, proof.public_key, rsa)?, proof));
    }

    let developer_key = developer_key.ok_or(VerifyError::RequiredProofMissing)?;
    if !missing.is_empty() || (!policy.any_of.is_empty() && !found_any_of) {
        return Err(VerifyError::RequiredProofMissing);
    }

    let message = signing_message(header.signed_header_data, parts.archive)
        .ok_or(VerifyError::HeaderInvalid)?;
    for (key, proof) in &checks {
        key.verify(&message, proof.signature)
            .map_err(|_| VerifyError::SignatureVerificationFailed)?;
    }

    Ok(Verified {
        id: id_from_hash(crx_id),
        public_key: developer_key,
        verified_contents: header.verified_contents,
        diff: parts.diff,
        archive: parts.archive,
    })
}

#[cfg(test)]
mod backend_tests {
 use super::*;
 #[test] fn der_rejects_noncanonical_lengths_and_trailing_data() {
  assert!(der_item(&mut &b"\x30\x81\x01\x00"[..],0x30).is_err());
  assert!(der_item(&mut &b"\x30\x82\x00\x80"[..],0x30).is_err());
  assert!(der_item(&mut &b"\x30\x80\x00\x00"[..],0x30).is_err());
  assert!(parse_key(&signature::ECDSA_P256_SHA256_ASN1,b"\x30\x00\x00",false).is_err());
 }
 #[test] fn real_store_proofs_reject_individual_signature_tampering() {
  let Ok(path)=std::env::var("QUESTNET_STORE_CRX_FIXTURE") else {return};
  let bytes=std::fs::read(path).unwrap();let parts=split(&bytes).unwrap();
  let header=decode_header(parts.header).unwrap();
  let proofs:Vec<_>=header.sha256_with_rsa.iter().chain(header.sha256_with_ecdsa.iter()).collect();
  assert!(proofs.len()>=2,"fixture should contain developer and publisher proofs");
  let keys=[crate::WEBSTORE_PUBLISHER_KEY_HASH];let policy=Policy{required_keys:&keys,any_of:&[]};
  assert!(verify(&bytes,&policy).is_ok());
  for proof in proofs {let index=proof.signature.as_ptr() as usize-bytes.as_ptr() as usize;let mut changed=bytes.clone();changed[index]^=1;assert!(verify(&changed,&policy).is_err());}
  let missing=[[0u8;32]];assert!(verify(&bytes,&Policy{required_keys:&missing,any_of:&[]}).is_err());
 }
}
