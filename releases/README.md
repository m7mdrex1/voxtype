# VoxType releases

Get public downloads from [GitHub Releases](https://github.com/m7mdrex1/voxtype/releases). The inventory below describes local artifacts in `<version>/windows-x64/`. Local binaries, installer signatures, and updater manifests are excluded from Git. Use the [handoff guide](../handoff/HANDOFF.md) to reproduce the build.

## 2.1.3 · Windows x64

| Local artifact under `2.1.3/windows-x64/` | SHA-256 |
| --- | --- |
| `VoxType_2.1.3_x64-setup.exe` | `1C8F3D11EAEC8D0348DC3935190BB21B6552E8027C369022CA21963404EC1CA9` |
| `VoxType_2.1.3_x64-setup.exe.sig` | `64C1A432EB2A59EA6C51F9DEA4B21EE0DA3EC94FB74F22AB6FC2F9FC6ADB9EBA` |
| `VoxType.exe` | `24522511A5BDDE603E39E631D9374182BC7714E9618D9CBD3FE18329307880B9` |

The patch uses the five-bar waveform throughout Windows and embeds window controls in Settings. The local NSIS updater signature and installation were verified on Windows.

## 2.1.2 · Windows x64

| Local artifact under `2.1.2/windows-x64/` | SHA-256 |
| --- | --- |
| `VoxType_2.1.2_x64-setup.exe` | `573031D70B112E36D0D6370632D4CB1511E19664F7063E59C2FA6C80E86A740F` |
| `VoxType_2.1.2_x64-setup.exe.sig` | `6371F0A8E845260B1A7C3A7710C2EE5866F29D539B699DEFF22C817FE82D44C3` |
| `VoxType.exe` | `B3029D8A76158CA49DAA0DDC7ABA63A70513097E530D391A6DA1E71D33E8C36E` |

These hashes describe the local build. Confirm GitHub downloads against the [published SHA-256 checksums](https://github.com/m7mdrex1/voxtype/releases/download/v2.1.2/SHA256SUMS.txt). The GitHub-built installer passed signature verification and a Microsoft Defender scan. The local desktop build stayed running with real-time protection enabled. See the [handoff](../handoff/HANDOFF.md) for verification and remaining checks.

The later waveform icon and title-bar changes have a local NSIS preview in the generated `app/src-tauri/target/release/bundle/nsis/` folder. Its installer SHA-256 is `0E57CAE85C69F3A6894BA95BC03E9846A8E35FA170CE4C89347EA755A1167E0A`. Use the published release for public downloads.

## 2.1.1 · Windows x64

| Local artifact under `2.1.1/windows-x64/` | SHA-256 |
| --- | --- |
| `VoxType_2.1.1_x64-setup.exe` | `C196EF3A87F3484FBF4933AA6F9823F20B2542F00EDEEC0A894929C2282FB393` |
| `VoxType_2.1.1_x64-setup.exe.sig` | `F8E019A5AD3E36326A71479B8B822EECF036FFF7BE000C99CF4E7341FD20B923` |
| `VoxType.exe` | `5F096EC3B7F0A640A6D3112FEEE8502B83C92A38D479E5AB6AE1826419871223` |

Local maintenance build with a verified Tauri updater signature. Defender real-time protection quarantined the installed executable after an earlier clean on-demand scan. Distribution and further installed testing are pending review of the detection. See the [handoff](../handoff/HANDOFF.md) for the test results.

## 2.1.0 · Windows x64

| Local artifact under `2.1.0/windows-x64/` | SHA-256 |
| --- | --- |
| `VoxType_2.1.0_x64-setup.exe` | `6E1BCC76A1E507089B6753A1896F181CC611EC67E7F4E7802FEC03D9DEC157AE` |
| `VoxType_2.1.0_x64-setup.exe.sig` | `0B51A74E9E07C733DAF11919E387D87284A14A77FCD2DC446CD54DF28A55B756` |
| `VoxType.exe` | `4785E4226FD068F799E8C29F1FD042A8193AE520BCA28050D76F9EEA00F01263` |

The local installer has a verified Tauri updater signature. GitHub Actions builds its own installer and signature for the release. For the in-app updater, start with an installed Windows build.

## 2.0.1 · Windows x64

| Artifact | SHA-256 |
| --- | --- |
| `2.0.1/windows-x64/VoxType_2.0.1_x64-setup.exe` | `3CEEF78206A41A70B61B7A4C2EA6D1ABC9CB41CA16B17105ACF0189E9324FD73` |
| `2.0.1/windows-x64/VoxType.exe` | `A91C691DE8B7F40F1E1CE7740440A3ACD78DAD8F50003293F2CBBEB99F8199A7` |

Both files report version 2.0.1 and are unsigned. The portable executable passed the Windows runtime smoke checks recorded in the [handoff](../handoff/HANDOFF.md). The setup executable was built and its checksum was verified. Installation and uninstall on a clean profile are pending.

## 2.0.0 archive

`2.0.0/windows-x64/VoxType.exe` is the pre-existing portable executable preserved from the original build folder. Its file metadata reports version 2.0.0. The archived binary was not rebuilt or smoke-tested during the reorganization.

SHA-256 · `4610B8CB4F8D13482C8CEBDD9DDA0C633CD7D11E1BF6CD869AAF16F1D4C3FF4C`
