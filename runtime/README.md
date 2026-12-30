# PDFium for Windows x64

The native reader loads `pdfium.dll` dynamically. The bundled DLL and the accompanying build and license files came from the Windows x64 wheel of [pypdfium2 5.16.0](https://pypi.org/project/pypdfium2/5.16.0/). No Python runtime is required.

| Item | Value |
| --- | --- |
| Distribution | `pypdfium2-5.16.0-py3-none-win_amd64.whl` |
| Wheel SHA-256 | `20b6c37a2e88c2f8a446f4c64fa782fb55851202026bff743583be7ea7be47dc` |
| PDFium | `161.0.8216.0` |
| DLL SHA-256 | `8ce04d95762c702e1ca4ad22dc32cb3fbc196db80d77dfc9b5682059cb127eaa` |

Keep `version.json`, `BUILD_LICENSES` and `LICENSES` alongside the native binary when redistributing. Check the published hash before substituting a different binary. The Rust binding is pinned by `Cargo.lock`.
