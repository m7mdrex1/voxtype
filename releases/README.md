# VoxType releases

Get public downloads from [GitHub Releases](https://github.com/m7mdrex1/voxtype/releases). The inventory below describes local artifacts in `<version>/windows-x64/`. Local binaries, installer signatures, and updater manifests are excluded from Git. Use the [handoff guide](../handoff/HANDOFF.md) to reproduce the build.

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
