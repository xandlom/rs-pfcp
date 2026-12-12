---
name: add-ie
description: Scaffold a new PFCP Information Element following project conventions
argument-hint: "<IeTypeName> <ie_type_number>"
---

Add a new Information Element to the rs-pfcp library. The arguments are the
PascalCase type name and the IE type number from 3GPP TS 29.244 Table 8.1.1-1.

Example invocations:
- `/add-ie PdrId 56`
- `/add-ie VolumeMeasurement 42`

## Steps

Work through these steps in order, completing each before moving on.

### 1. Read context

Before writing anything, read:
- `src/ie/mod.rs` — understand IeType enum structure and module registration pattern
- An existing simple IE for reference (e.g. `src/ie/pdr_id.rs`)
- `docs/reference/ie-support.md` — to understand the tracking format

### 2. Create the IE module

Create `src/ie/<snake_case_name>.rs` implementing:

```rust
use crate::error::PfcpError;
use crate::ie::{Ie, IeType};

#[derive(Debug, Clone, PartialEq)]
pub struct <IeTypeName> {
    // fields per 3GPP TS 29.244 Section 8.2.X
}

impl <IeTypeName> {
    pub fn new(...) -> Self { ... }

    pub fn marshal(&self) -> Vec<u8> {
        // encode value bytes (no TLV header — Ie::new handles that)
        todo!()
    }

    pub fn unmarshal(data: &[u8]) -> Result<Self, PfcpError> {
        if data.is_empty() {
            return Err(PfcpError::invalid_length(
                "<IeTypeName>",
                IeType::<IeTypeName>,
                1,
                data.len(),
            ));
        }
        todo!()
    }

    pub fn to_ie(&self) -> Ie {
        Ie::new(IeType::<IeTypeName>, self.marshal())
    }
}
```

Rules:
- `marshal()` returns only the value bytes — never include the TLV header
- `unmarshal()` receives only the value bytes — no TLV header present
- Return `PfcpError::invalid_length(...)` (or the `InvalidLength { ie_name, ie_type, expected, actual }` variant directly) for short buffers
- Return `PfcpError::invalid_value(...)` for invalid field values
- No panics — always return `Result`
- `.to_ie()` is the project convention for wrapping into an `Ie` — there is no blanket `From<&T> for Ie` impl

### 3. Register in mod.rs

In `src/ie/mod.rs`, add in four places:

**a) `IeType` enum** — insert in numeric order by IE type number:
```rust
<IeTypeName> = <number>,
```

**b) `impl From<u16> for IeType`** — map `<number> => IeType::<IeTypeName>,` (without this, `Ie::unmarshal()` decodes the IE as `IeType::Unknown`):
```rust
<number> => IeType::<IeTypeName>,
```

**c) Module declaration and re-export** — near other IE modules:
```rust
pub mod <snake_case_name>;
pub use <snake_case_name>::<IeTypeName>;
```

**d) If the IE should support `ParseIe`**, add to the `impl_parse_ie!` macro invocation block in `src/ie/mod.rs`:
```rust
impl_parse_ie!(<IeTypeName>);
```

### 4. Write tests

In `src/ie/<snake_case_name>.rs`, add a `#[cfg(test)]` module with at minimum:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::PfcpError;

    #[test]
    fn test_marshal_unmarshal_round_trip() {
        let original = <IeTypeName>::new(...);
        let bytes = original.marshal();
        let parsed = <IeTypeName>::unmarshal(&bytes).unwrap();
        assert_eq!(parsed, original);
    }

    #[test]
    fn test_unmarshal_short_buffer() {
        let result = <IeTypeName>::unmarshal(&[]);
        assert!(matches!(result, Err(PfcpError::InvalidLength { .. })));
    }
}
```

Add edge case tests for boundary values, flag combinations, or invalid inputs
as appropriate for the IE's structure.

### 5. Verify

```bash
cargo test ie::<snake_case_name>
cargo clippy --all-targets --all-features -- -D warnings
```

Fix any warnings before proceeding.

### 6. Regenerate ie-support.md and verify docs

If the module filename differs from snake_case of `<IeTypeName>`, add an entry to `MODULE_OVERRIDES` in `scripts/check-docs.py`. Then regenerate and verify:

```bash
python3 scripts/check-docs.py --generate-ie-table
python3 scripts/check-docs.py --check
```

### 7. Commit

Use conventional commit format:
```
feat(ie): add <IeTypeName> IE (type <number>)
```
