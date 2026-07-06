# Estate Pi deployment (Section J / Wave C6)

Install the T.A. Estate home hub as a systemd service on Raspberry Pi (or any Linux SBC).

## Build (on dev machine)

```bash
export TMPDIR=/home/ko/Projects/T.A./ta-the-attendant/.tmp
export CARGO_TARGET_DIR=$TMPDIR/cargo-target
cd /home/ko/Projects/T.A./ta-the-attendant
python3 scripts/build-ta.py --estate
# Binary: target/release/ta-estate (or $CARGO_TARGET_DIR/release/ta-estate)
```

Cross-compile for Pi (optional):

```bash
rustup target add aarch64-unknown-linux-gnu
cargo build -p ta-estate --release --target aarch64-unknown-linux-gnu --features llm-llama
```

## Install on Pi

```bash
# On the Pi (as root or with sudo)
sudo useradd --system --home /var/lib/ta --shell /usr/sbin/nologin ta || true
sudo mkdir -p /opt/ta-estate /var/lib/ta/estate/models
sudo cp ta-estate /opt/ta-estate/estate
sudo cp apps/estate/ta-estate.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable ta-estate.service
sudo systemctl start ta-estate.service
```

Copy GGUF model to `/var/lib/ta/estate/models/estate-7b.gguf` (see `models/llm/README.md`).

## Verify

```bash
sudo systemctl status ta-estate.service
curl -s http://127.0.0.1:8473/api/health
curl -s http://127.0.0.1:8473/api/mesh/peers
journalctl -u ta-estate.service -n 50 --no-pager
```

## Pass criteria (CP-01 / Section J)

- `Active: active (running)` in systemctl
- Health endpoint returns 200
- Desktop can set `llm_mode = "estate"` and receive non-mock replies on LAN

## Troubleshooting

| Issue | Fix |
|-------|-----|
| Permission denied on `/var/lib/ta` | `sudo chown -R ta:ta /var/lib/ta` |
| GGUF not loaded | Check `RUST_LOG=info` logs; confirm model path and `llm-llama` feature |
| Port 8473 in use | Change `--bind` in `ta-estate.service` |

Service unit: [ta-estate.service](ta-estate.service)
