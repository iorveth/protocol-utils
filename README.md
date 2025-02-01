# protocol-testutils

Rust based testutils to support e2e tests with D-Chain localnet and testnet

## Usage

Make sure you have the docker-compose file locally.
else
```bash
curl -O https://raw.githubusercontent.com/verida/protocol-testutils/main/docker-compose.yml
```

```rust
use protocol_testutils::network;

struct TestEntity {
    pub addr: String,
    pub keypair: KeyPair,
    pub mnemonic: String
}

impl TestEntity {
    pub fn new() -> Self {
        let keypair = KeyPair::gen();
        let addr = keypair.address();
        Self { addr, keypair }
    }

    // GRPC
    pub fn sign(&self, msg: &str) -> String {
        self.keypair.sign(msg)
    }
}

struct SPVTestEnv {
    network: Network,
    pub supplier: TestEntity
    pub vcapi: VcApi
    client: cli::Client
    vc_template_id: String
}

// define if the D-Chain network is local / remote
// set TestEnvionment (Setup / Teardown) Local Network
// -- define number of nodes
//



```
