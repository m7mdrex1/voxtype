# VoxType releases

Windows artifacts are stored under `<version>/windows-x64/`. The app binaries and installers are local release files excluded from Git. Use the [handoff guide](../handoff/HANDOFF.md) to reproduce the build from a source checkout.

## 2.0.1 · Windows x64

| Artifact | SHA-256 |
| --- | --- |
| [Windows setup](2.0.1/windows-x64/VoxType_2.0.1_x64-setup.exe) | `3CEEF78206A41A70B61B7A4C2EA6D1ABC9CB41CA16B17105ACF0189E9324FD73` |
| [Portable VoxType](2.0.1/windows-x64/VoxType.exe) | `A91C691DE8B7F40F1E1CE7740440A3ACD78DAD8F50003293F2CBBEB99F8199A7` |

Both files report version 2.0.1 and are unsigned. The portable executable passed the Windows runtime smoke checks recorded in the [handoff](../handoff/HANDOFF.md). The setup executable was built and its checksum was verified. Installation and uninstall on a clean profile are pending.

## 2.0.0 archive

[VoxType.exe](2.0.0/windows-x64/VoxType.exe) is the pre-existing portable executable preserved from the original build folder. Its file metadata reports version 2.0.0. The archived binary was not rebuilt or smoke-tested during the reorganization.

SHA-256 · `4610B8CB4F8D13482C8CEBDD9DDA0C633CD7D11E1BF6CD869AAF16F1D4C3FF4C`
