use super::types::TxResponse;
use crate::errors::{CliError, Error};

// Function to parse code ID from TxResponse
pub fn parse_code_id(response: &TxResponse) -> Result<u64, Error> {
    // Look for store_code event and code_id attribute
    for event in &response.events {
        if event.event_type == "store_code" {
            for attr in &event.attributes {
                if attr.key == "code_id" {
                    let code_id = attr
                        .value
                        .parse::<u64>()
                        .map_err(|e| Error::Cli(CliError::ParseCodeId(e.to_string())))?;
                    return Ok(code_id);
                }
            }
        }
    }

    Err(Error::Cli(CliError::ExtractData(
        "code_id not found in response".into(),
    )))
}

// Function to parse checksum from TxResponse
pub fn parse_checksum(response: &TxResponse) -> Result<String, Error> {
    // Look for store_code event and code_checksum attribute
    for event in &response.events {
        if event.event_type == "store_code" {
            for attr in &event.attributes {
                if attr.key == "code_checksum" {
                    return Ok(attr.value.to_owned());
                }
            }
        }
    }

    Err(Error::Cli(CliError::ExtractData(
        "code_id not found in response".into(),
    )))
}

/// Parses a transaction response to extract a contract address from the events.
/// This function looks specifically for an 'instantiate' event that contains
/// a '_contract_address' attribute.
pub fn parse_contract_address(response: &TxResponse) -> Result<String, Error> {
    // Iterate through all events looking for the instantiate event
    for event in &response.events {
        // Check if this is an instantiate event
        if event.event_type == "instantiate" {
            // Search through the event's attributes for the contract address
            for attr in &event.attributes {
                if attr.key == "_contract_address" {
                    // We found the contract address, return it
                    return Ok(attr.value.to_owned());
                }
            }
        }
    }

    // If we've searched all events and haven't found the address, return an error
    Err(Error::Cli(CliError::ExtractData(
        "_contract_address not found in response".into(),
    )))
}

// Notary
pub fn parse_notary_info_id(response: &TxResponse) -> Result<u64, Error> {
    // Find the event with type "d.notary.v1.EventRegisterNotaryInfo"
    for event in &response.events {
        if event.event_type == "d.notary.v1.EventRegisterNotaryInfo" {
            // Find the attribute with key "id"
            for attr in &event.attributes {
                if attr.key == "id" {
                    // Remove the quotes from the value and parse to u64
                    let id_str = attr.value.trim_matches('"');
                    let id = id_str
                        .parse::<u64>()
                        .map_err(|e: std::num::ParseIntError| {
                            Error::Cli(CliError::ParseNotaryId(e.to_string()))
                        })?;
                    return Ok(id);
                }
            }
        }
    }

    Err(Error::Cli(CliError::ExtractData(
        "notary_info_id not found in response".into(),
    )))
}
