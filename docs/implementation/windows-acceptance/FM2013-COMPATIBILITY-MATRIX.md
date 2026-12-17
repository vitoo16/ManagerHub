# FM2013 compatibility matrix

The local program executable reported `13.3.3f359652`. The table distinguishes executable build from the metadata embedded in each save. The repository recognises AFE v4 with seven supported Rust database layouts (`0x757`, `0x75f`, `0x763`, `0x765`, `0x76e`, `0x773`, `0x774`). The browser compatibility catalogue separately lists known build strings. See [offline decoder research](../../research/fmrte/25-fm2013-offline-save-decoder.md).

| Fixture | Save summary build | Database | Container | Evidence |
| --- | --- | --- | --- | --- |
| A · owner-authorized career | `13.3.3` | `0x774` | compressed AFE | Browser decoder verified compatibility profile. Master and copy SHA-256 matched. |
| B · local FM2013 tutorial shipped with the game | `13.0.2b326143` | `0x76e` | compressed AFE | Browser decoder verified compatibility profile. Master and copy SHA-256 matched. |
| Other supported build strings and uncompressed forms | Varies | Varies | AFE | NOT TESTED with an authentic corpus in this audit. |
| FM2026 and other editions | Independent | Independent | Independent | N/A for positive acceptance. The audited adapter targets FM2013. Actual other-edition rejection remains NOT TESTED. |

Fixture A retained its shorter save build label even though the installed executable has the longer exact build. Both samples passed the structural footer checks. The audit did not perform a new HMAC verification. This audit identifies both as FM2013. The sample set lacks independently enrolled current-build careers at 10k/50k/150k players, an uncompressed sample, and longitudinal coverage.

## Entity counts from both browser and Rust decoding

| Fixture | Player | Staff | Club | Team | Nation | Competition | Stadium |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| A | 4,058 | 1,695 | 45,164 | 88,120 | 237 | 2,880 | 26,211 |
| B | 5,087 | 2,509 | 42,825 | 82,410 | 237 | 2,822 | 25,523 |

## Independent field readback

FM2013 loaded a separate SHA-256-matched copy of A. The selected profiles were matched to the Rust projections by exact UID. The local worksheet retains the real UID values. A-P1 and A-P2 are evidence references used in this public copy. This covers two profiles from one career. The saved screenshot and filtered readback are held locally.

| Entity UID | Field | Giá trị trong game | Giá trị ManagerHub | Exact build | Nguồn đối chiếu | Kết quả |
| --- | --- | --- | --- | --- | --- | --- |
| A-P1 | UID / club membership | Matching UID and club from the game squad | Same UID and club in Rust | `13.3.3f359652` | FM2013 profile and squad on A; Rust Realism profile | PASS |
| A-P1 | Finishing / Passing | 16 / 16 | 16 / 16 | `13.3.3f359652` | Same-save FM2013 profile and Rust Realism profile | PASS |
| A-P1 | Determination | 19 | 19 | `13.3.3f359652` | Same-save FM2013 profile and Rust Realism profile | PASS |
| A-P1 | Acceleration / Stamina | 15 / 18 | 15 / 18 | `13.3.3f359652` | Same-save FM2013 profile and Rust Realism profile | PASS |
| A-P1 | Contract expiry | 30 June 2015 | 2015-06-30 | `13.3.3f359652` | Same-save FM2013 profile and Rust Realism profile | PASS |
| A-P1 | Weekly wage | $300K per week, rounded and in configured game currency | £180,000 per week, stored | `13.3.3f359652` | Different units and display precision | NOT TESTED |
| A-P2 | Youth contract expiry | 30 June 2013 | Pre-fix 1900-01-02. Remediation reports unknown. | `13.3.3f359652` | Same-save FM2013 profile and GPUI Club Planning | FAIL |
| — | Remaining entity keys and relationships, names, nationality, clubs | — | — | `13.3.3f359652` reference executable | Same-save FM2013 UI | NOT TESTED |
| — | Positions, foot, technical, mental, physical and goalkeeper fields | — | — | `13.3.3f359652` reference executable | Same-save FM2013 and FMRTE UI | NOT TESTED |
| — | Contract, wages, expiry, loan, staff attributes and club finances | — | — | `13.3.3f359652` reference executable | Same-save FM2013 and FMRTE UI | NOT TESTED |
| — | Actual CA/PA | — | Editor source values presented and kept stable through a draft | `13.3.3f359652` reference executable | Editor projection and same-save FMRTE | NOT TESTED |

Source-bound local test archives contain the private original paths and hashes. Real game rows must be matched by entity UID and provenance before any field acceptance is recorded.

## Additional version coverage

| Family / metadata | Source status | This audit |
| --- | --- | --- |
| AFE `13.0.0d288310`, `13.0.0d293246`, `13.0.0d293986`, `13.0.0d302366`, `13.0.0d308866`, `13.0.2b325285` | Registered browser profiles | NOT TESTED with authentic copies |
| AFE `13.3`, `13.3.3f359652` as embedded strings | Registered browser profiles | NOT TESTED with those exact embedded strings. The local executable reports the longer retail build, while sample A embeds `13.3.3`. |
| FMF `13.3.3` | Browser research entry. The Rust archive reader rejects FMF. | NOT TESTED with an authentic FMF source. |
| Alternate regional executables and formats | Need independently verified adapter/scope | NOT TESTED. FMRTE release support does not establish ManagerHub support. |
