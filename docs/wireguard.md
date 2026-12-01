# WireGuard nodes

Clashfork runs WireGuard as a standard Mihomo outbound (`type: wireguard`) inside the same
service-owned TUN session as Trojan, Shadowsocks, VMess, and VLESS nodes. WireGuard credentials
stay in the protected local credential store; the renderer only receives the node name, service,
protocol label, and latency metadata.

## Subscription import

Paste an HTTPS Clash/Mihomo subscription in **Nodes → Add Nodes**. WireGuard entries are accepted
in both Mihomo forms:

- A flat single-peer entry with `server`, `port`, and `public-key` at the top level.
- A `peers` list, where each peer carries its own `server`, `port`, `public-key`, and
  `allowed-ips`.

The importer normalizes flat entries into an explicit one-peer list so supplied `AllowedIPs` are
kept exactly. When a flat entry omits `allowed-ips`, Clashfork uses a catch-all for each configured
tunnel family: `0.0.0.0/0` when `ip` is present and `::/0` when `ipv6` is present. Explicit peers
must include `allowed-ips`.

Supported fields are `ip`, `ipv6`, `private-key`, `public-key`, `pre-shared-key`, `allowed-ips`,
`reserved`, `server`, `port`, `peers`, `persistent-keepalive`, `udp`, and `mtu`. Endpoints may be
IPv4, hostnames, or bracketed/plain IPv6 addresses. Keys must be standard base64 that decodes to
exactly 32 bytes. `reserved` accepts three bytes as a list or as a base64 string.

The importer rejects malformed addresses, prefixes, keys, ports, and options that change
connection behavior outside the supported model. This includes AmneziaWG options, proxy chaining
(`dialer-proxy`), custom remote DNS (`remote-dns-resolve`/`dns`), and other unknown WireGuard
options. Errors never echo key material or endpoint values.

## Local `.conf` import

Use **Import WireGuard file** on the Nodes page. The Windows file picker accepts a UTF-8 `.conf`
file up to 64 KiB. The file must contain exactly one `[Interface]` and one `[Peer]` section:

- `[Interface]`: `PrivateKey`, `Address` with at most one IPv4 and one IPv6 address, optional
  `MTU`. `DNS` and `ListenPort` are accepted but ignored because Clashfork manages DNS and the
  Mihomo process lifecycle.
- `[Peer]`: `PublicKey`, `Endpoint`, optional `PresharedKey`, `AllowedIPs`, and
  `PersistentKeepalive`.

The preview shows the node name and the DNS/ListenPort notice. The node is saved under **Manual
nodes** only after confirmation. If `AllowedIPs` is omitted, the same per-family catch-all applies.
Hooks and script directives (`PreUp`, `PostUp`, `PreDown`, `PostDown`, `SaveConfig`), duplicate
directives, unknown sections or directives, multiple peers, multiple addresses in one family, and
invalid endpoints or keys are rejected with redacted errors.

## Runtime behavior

- WireGuard nodes appear alongside other nodes and can be selected in Global mode, as a Ruleset
  destination, or as the **Everything else** fallback.
- UDP is enabled by default and remains subject to the selected Clashfork rules. An explicit
  `udp: false` is preserved.
- Import and refresh never change the running session. A changed selected definition is reported
  until the next reconnect.
- Latency tests are user-initiated from Nodes and use the existing exact-definition fingerprint.
  Rotating a private key or preshared key keeps the node ID and references, but invalidates the
  previous latency result.
- A failed subscription refresh keeps the cached nodes, quota, and credentials.

## Out of scope in this release

WireGuard share links, multi-peer `.conf` files, and exporting WireGuard profiles from Clashfork
are not supported. Multi-peer WireGuard remains available only through subscription `peers` lists.
