# V5 Research Notes

## DOI metadata

The editor queries one DOI at a time with Crossref's `/works/{doi}` endpoint. Fields are staged in the detail editor and are not committed until the user saves. Crossref records are deposited by publishers and can be incomplete; users should review them before saving. The lookup needs an internet connection and `curl.exe`.

## PDF reading and annotation

Paper Vault records a page number, selected quote, and note in SQLite. The system PDF viewer cannot provide a stable cross-application API for writing embedded highlights, so annotations remain sidecar records. An embedded reader can be considered separately if users need synchronized highlighting and page navigation.

## OCR and full text

The app uses `pdftotext` for normal text extraction and Tesseract for optional OCR. Availability and language packs depend on the user's installation. OCR output is local and is stored in the library database for search.

## Sync

No default cloud is selected. A sync design needs a target, account model, encryption at rest/in transit, attachment transfer, conflict resolution, and recovery behavior. Until those decisions are made, folder backups are the safe supported portability path.

## Local AI

No model or provider is bundled. A production feature needs a user-selected local runtime, model download/storage policy, hardware requirements, context limits for long PDFs, and a way to keep private library text out of external services. The current release keeps extracted text local and does not send it to an AI service.

## 中文说明

DOI 查询使用 Crossref 单条作品接口，结果先暂存在详情编辑器，只有用户保存后才写入数据库。出版社提交的数据可能不完整，需要人工复核。该操作需要网络和 `curl.exe`。

摘录、页码和批注目前作为 SQLite 记录关联到文献。系统 PDF 阅读器没有稳定的跨应用写入接口，因此当前批注不会嵌入 PDF。若需要阅读器内同步高亮和页码跳转，可单独评估内置阅读器。

普通 PDF 文本由 `pdftotext` 提取，可选 OCR 由 Tesseract 完成，具体能力取决于用户安装的程序和语言包。文本保存在本地数据库中用于搜索。

同步尚未选定云服务。确定同步目标前，需要设计账户、传输与静态加密、附件传输、冲突处理和数据恢复。因此当前支持目录备份。

应用没有捆绑 AI 模型或服务。若要实现本地 AI，需要先确定本地推理运行时、模型下载与存储策略、硬件要求、长 PDF 上下文处理和隐私边界。当前版本不会将文库文本发送给 AI 服务。
