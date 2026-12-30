# RAVEL — Native C/C++ Acceleration Plan

## Rencana Arsitektur Native: C & C++ File-Asli Bekerja Sama dengan Rust

> Status: **suplemen normatif** atas `PLAN-1.md`. Jika dokumen ini dan
> `PLAN-1.md` bertentangan, keputusan keamanan dan evidence-first di
> `PLAN-1.md` yang menang; dokumen ini hanya memperdalam lapisan native
> (C/C++) dan jembatan AI/MCP/Python yang di PLAN-1 sudah digariskan
> (khususnya §13–§14, §22, §24–§26, PHASE-01/04/14/17).
>
> Bahasa: Indonesia sebagai bahasa utama, istilah teknis dalam bahasa
> Inggris dipertahankan apa adanya.

### Cara membaca dokumen ini

- **NCC** = fase dalam rencana ini (`NCC-00` … `NCC-14`), berdampingan dengan
  numbering `PHASE-xx` di PLAN-1. Setiap fase punya tugas atomik, artefak
  bukti (evidence artifact), dan gerbang (gate) yang terukur.
- **Klaim hanya dari bukti.** Seperti PLAN-1: tidak ada versi upstream,
  lisensi, atau angka performa yang ditulis tanpa verifikasi. Item yang
  belum diverifikasi ditulis eksplisit sebagai **penelitian (research task)**
  dengan pemilik fase, bukan sebagai fakta.
- **File asli, bukan string.** Semua kode native hidup sebagai file
  `.c` / `.cpp` / `.h` di disk (mulai dari `crates/native-probe/native/`),
  dikompilasi oleh build owner (`cc` atau CMake sesuai keputusan spike
  NCC-00). Tidak ada source native yang di-embed sebagai string di Rust.

## 0. Konsensus awal dari bukti yang sudah ada

Rencana ini tidak mulai dari nol. Bukti yang sudah tercatat di repo:

| Bukti | Isi | Sumber |
|---|---|---|
| Seam C ABI spike | Wrapper Rust aman di atas TU C++: error code opaque, buffer length-delimited, `unsafe` terbatas satu crate | `crates/native-probe`, SPIKE-6 |
| Handle façade | Context opaque RAII, counter hanya naik saat sukses, null-context → typed error | SPIKE-8 |
| Kernel entropi + BMH search (C++) | Entropi ≈3,7× dan Boyer-Moore-Horspool ≈83× referensi Rust naif pada buffer 1 MiB (dev machine) | SPIKE-9 |
| Kernel CRC-32 (C murni) | TU `ravel_crc32.c` table-driven tanpa runtime init; ≈1,5× referensi Rust table pada 1 MiB (dev machine) | SPIKE-9 follow-up |
| Adopsi bersyarat | C++ first-party via `cxx` **atau** C via audited C ABI; LLVM spike-gated | ADR-0013, ADR-0014 |

Konsekuensi: rencana ini adalah **perluasan bertahap dari seam yang sudah
terbukti**, bukan rewrite. Setiap kernel baru wajib melewati gerbang yang
sama: parity test terhadap referensi Rust, benchmark pada corpus bernama,
dan keputusan adopsi tertulis (adopt / reject) per kernel.

## 1. Prinsip arsitektur

### 1.1 Pembagian tanggung jawab (control plane vs compute plane)

| Lapisan | Pemilik | Isi |
|---|---|---|
| **Control plane (Rust)** | `app-core`, `app-services`, `mcp-server`, crates domain | Project & persistence, otorisasi tier MCP, consent debugging, sandbox policy, AI agent orchestration, UI/IPC, audit, release gates. Tidak ada logika berat per-byte di sini selain orkestrasi. |
| **Compute plane (C++)** | crate native C++ per domain | Kernel berat yang terbukti lebih cepat: entropi, pencarian substring/pola, YARA-subset matching, fingerprint diff, layout graf besar, pass simplifikasi decompiler. |
| **Stable kernel plane (C)** | crate native C per domain | Primitif byte-level yang harus stabil, auditable, dan bebas dependensi runtime: CRC32, Adler-32, FNV-1a, histogram, string extraction, checksumming, konstruksi tabel statis. |
| **Jembatan** | Header `.h` + wrapper Rust per crate | Satu header C per TU native; wrapper Rust tipis, `unsafe` terkurung di crate pemiliknya, error code dipetakan ke error typed domain. |

Aturan keras:

1. Rust tetap pemilik **semua keputusan keamanan**: tidak ada kernel native
   yang bisa membuka file, jaringan, atau proses atas inisiatif sendiri.
   Kernel menerima buffer in-memory dan mengembalikan nilai; tidak ada
   callback ke Rust dari dalam kernel kecuali yang didesain di NCC-01.
2. Kode C/C++ **tidak pernah** menerima path filesystem mentah dari caller
   yang tidak tepercaya tanpa validasi Rust di depannya (defense in depth:
   validasi di Rust, re-validasi murah di native untuk invariants kritis).
3. Setiap simbol yang diekspor ke Rust terdaftar di header bersama. Tidak
   ada simbol native "tersembunyi" yang dipanggil lewat `dlsym` string
   kecuali di spike yang berlabel jelas.
4. `unsafe` Rust hanya boleh hidup di crate pemilik seam native. Crate
   domain lain (`binary-intelligence`, `decompiler-native`, dll.) memanggil
   **wrapper aman**, bukan `extern "C"` mentah.

### 1.2 Mengapa C *dan* C++ (bukan salah satu)

| Kriteria | C (`.c`) | C++ (`.cpp`) |
|---|---|---|
| Biaya audit | Rendah: satu TU, tanpa template/exception/RTTI | Lebih tinggi: RAII, STL, template harus dibatasi profilnya |
| Peran ideal | Primitif byte stabil: CRC, hash, histogram, pencarian sederhana | Algoritma kaya struktur: matcher pola, layout graf, pass decompiler, struktur data tanpa alokasi per panggilan |
| Risiko khas | Pointer arithmetic manual, overflow | Exception melewati ABI (dilarang), alokasi tak terkontrol, UB dari lifetime |
| Profil wajib | `-std=c11` (atau lebih baru setelah spike), tanpa dependensi eksternal | `-std=c++17` minimum, exceptions & RTTI **dimatikan** di TU kernel, alokasi dibatasi/di-preallocate |

Keputusan per kernel dicatat di tabel NCC-02/NCC-03 dengan alasan
(auditability, performa terukur, portabilitas 8 target).

### 1.3 Di mana native *tidak* dipakai

- Parsing format biner utama tetap di Rust (`object` crate) sampai ada
  bukti diferensial bahwa parser C/C++ lebih benar *dan* lebih aman.
  Parser native hanya untuk sub-parser yang dibatasi ketat (mis. entropy
  sampling, string extraction) dengan fuzz gate.
- Penyimpanan, jaringan, UI, dan otorisasi tidak pernah di native.
- Jika benchmark pada corpus referensi menunjukkan Rust sama cepat,
  kernel tetap di Rust. "Native demi native" dilarang.

## 2. Kontrak ABI bersama (diringkas; detail di NCC-01)

1. **Satu header per TU**, kompatibel C dan C++ (`extern "C"` guards),
   tanpa tipe STL/RAII di permukaan.
2. **Buffer rules:** semua slice adalah `(ptr, len)`; `len == 0` mengizinkan
   `ptr == NULL`; `ptr == NULL && len > 0` adalah error kontrak `-2`.
3. **Error codes:** `0` sukses, positif hanya jika didefinisikan per fungsi
   (mis. `1` = tidak ditemukan pada pencarian), negatif = error kontrak
   (`-1` null out, `-2` null input, `-3` overflow, `-4` null context).
   Kode baru ditambahkan, tidak pernah di-repurpose.
4. **Kepemilikan:** tidak ada alokasi yang kepemilikannya pindah melewati
   ABI kecuali handle context eksplisit (create/destroy). Hasil besar
   ditulis ke buffer caller atau dikembalikan sebagai handle.
5. **Thread-safety:** setiap fungsi dinyatakan eksplisit: *stateless*
   (aman dipanggil konkuren) atau *context-bound* (satu context =
   satu pemanggil pada satu waktu, kecuali dinyatakan lain).
6. **Versi ABI:** `*_abi_version()` per TU; perubahan breaking menaikkan
   versi dan disimpan sebagai simbol lama minimal satu rilis
   (kebijakan di NCC-14).
7. **Sanitasi:** semua TU wajib lolos ASan+UBSan pada test suite crate-nya
   sebelum merge; pelanggaran sanitizer = blocker, bukan warning.

## 3. Capability honesty untuk native

Tier mengikuti PLAN-1 §4.2, diterapkan per **kernel × target**:

| Tier | Arti untuk kernel native |
|---|---|
| T0 | Spike: bekerja di satu mesin dev, belum di CI matrix |
| T1 | Parity + fuzz-smoke hijau di CI 3 OS host (Linux/Windows/macOS) |
| T2 | Benchmark corpus bernama menang dari referensi Rust pada profil referensi; sanitizer gate hijau di CI |
| T3 | Dipakai jalur produksi (service layer) dengan provenance tercatat per hasil (nama kernel + versi ABI + digest input) |

Klaim "didukung C++" tanpa tier dan bukti per kernel dilarang muncul di
UI, release notes, maupun dokumentasi.

## 4. Peta fase (ringkas)

| Fase | Nama | Inti | Prasyarat |
|---|---|---|---|
| NCC-00 | Build ownership & toolchain native | cc vs CMake spike, export symbol control, sanitizer CI | PLAN-1 PHASE-01/04 |
| NCC-01 | Kontrak C ABI v2 | Header-first, error/ownership/thread rules, ABI versioning | NCC-00 |
| NCC-02 | Kernel C: primitif byte | CRC32 (ada), Adler-32, FNV-1a, histogram, string scan | NCC-01 |
| NCC-03 | Kernel C++: pencarian & pola | BMH (ada), Aho-Corasick multi-pattern, YARA-subset engine | NCC-01 |
| NCC-04 | Kernel C++: entropi & klasifikasi | Entropi per-section/per-window, klasifikasi section, packer signals | NCC-03 |
| NCC-05 | Native diff & fingerprint | Hashing struktur fungsi, fingerprint hashing cepat | NCC-02/03 |
| NCC-06 | Native decompiler passes | Simplifikasi & structuring C++ di balik IR, differential vs Rust | NCC-01, PHASE-09 |
| NCC-07 | Native graph engine | Dominators/loops/layout data-prep untuk graf besar | NCC-03 |
| NCC-08 | Native disassembly support | Keputusan Capstone/iced-x86 peran C++; differential decoder fuzz | NCC-00, riset lisensi |
| NCC-09 | Native instrumentation & debug helpers | Helper C++ untuk sandbox/debugger di belakang consent | PHASE-15, NCC-01 |
| NCC-10 | Python automation stack | Sidecar vs PyO3 spike, paritas MCP↔Python, sandbox per-OS | PHASE-13/17 |
| NCC-11 | MCP AI full-stack | Semua tool MCP punya pasangan Python + bukti native di belakangnya | NCC-10 |
| NCC-12 | Native AI support | Inference lokal (spike ONNX/GGUF), tokenisasi, embedding — semua spike-gated | NCC-11 |
| NCC-13 | Performance & fuzz campaigns | Budget per kernel di CI, libFuzzer/AFL++, differential corpus | NCC-02..08 |
| NCC-14 | Packaging, governance & audit | Linking per OS, SBOM native, ABI semver, review checklist | NCC-01..13 |
| NCC-15 | GPU & CPU acceleration | SIMD CPU + GPU compute (WGSL utama; CUDA/Vulkan/Metal/DirectCompute spike) dengan fallback CPU wajib | NCC-02..04, NCC-13 |

Detail atomik tiap fase ada di §45 dokumen ini (gaya yang sama dengan
PLAN-1 §45.1: tugas atomik → artefak bukti → gerbang).

## 5. Jembatan AI / MCP / Python (ringkasan arsitektur)

Target akhir: tiga permukaan yang **setara fungsinya** di atas satu service
layer Rust, tanpa satu pun yang bisa melewati gerbang keamanan:

```text
                    ┌────────────────────────────┐
  UI (Lit/Tauri) ──▶│                            │
  MCP client ──────▶│  app-services (Rust)       │──▶ kernel C/C++ (file asli)
  Python sidecar ──▶│  tier • consent • audit    │──▶ SQLite / project store
  AI agents ───────▶│                            │
                    └────────────────────────────┘
```

Prinsip:

1. **Satu gerbang.** Python, MCP, AI agents, dan UI semuanya masuk lewat
   `app-services`. Tidak ada jalur Python→native langsung, tidak ada
   MCP→native langsung.
2. **Paritas terukur.** Setiap tool MCP memiliki pasangan operasi Python
   (bukan sebaliknya): tabel paritas di NCC-11 adalah artefak bukti, dan
   CI menjalankan smoke yang sama lewat kedua permukaan.
3. **Python tidak mengeksekusi native mentah.** Script Python memanggil
   operasi service yang sudah tervalidasi policy (`scripting` crate:
   allowlist command, cap output/timeout, redaksi secret, status terminal).
   Pemanggilan kernel C/C++ hanya terjadi di dalam service Rust.
4. **AI evidence-first tetap berlaku.** Kernel native yang dipakai di
   jalur AI wajib mencatat provenance (kernel, versi ABI, digest input)
   ke dalam evidence pack; klaim tanpa provenance tidak naik ke finding.
5. **Offline-first.** Fitur AI lokal dan Python sidecar harus berfungsi
   tanpa jaringan; panggilan provider eksternal tetap opt-in dengan
   disclosure (PLAN-1 PHASE-14).

## 6. Keamanan lapisan native (ringkasan; detail per fase)

Ancaman utama yang secara eksplisit dimitigasi rencana ini:

| Ancaman | Mitigasi wajib |
|---|---|
| Input sampel berbahaya memicu UB di parser/kernel C/C++ | Fuzz campaign + ASan/UBSan gate; buffer rules NCC-01; tidak ada parser format penuh di native tanpa differential corpus |
| Alokasi tak terbatas dari input | Semua alokasi native dibatasi konstanta per kernel; cap diteruskan dari Rust, diverifikasi di native |
| Exception/RTTI C++ bocor melewati ABI | TU kernel: exceptions/RTTI mati; `noexcept` di permukaan; wrapper Rust memetakan semua kode keluar |
| Supply-chain native (lib eksternal) | Pin versi + hash, audit lisensi sebelum vendoring (NCC-08 riset), SBOM native di NCC-14 |
| Python script jahat | Sandbox per-OS (NCC-10), deny-by-default FS/network dari `scripting` policy, audit per run |
| MCP client memalsukan tier untuk menembus kernel berat | Tier gate tetap di Rust sebelum dispatch; kernel tidak menerima parameter tier |
| Shader/driver GPU bermasalah (hang, device-loss, hasil berbeda) | Chunking di bawah watchdog, timeout → fallback CPU sebagai error typed; shader hanya dari repo; determinisme lintas backend diuji per kernel (NCC-15) |

## 7. Aturan eksekusi (sama dengan PLAN-1)

1. Commit maksimal 3 file perubahan per commit; hanya di repo ini.
2. TDD untuk perilaku baru: test ditulis dulu, dilihat gagalnya, baru
   implementasi minimal.
3. Setiap kernel native wajib: parity test vs referensi Rust, benchmark
   pada corpus bernama, keputusan adopt/reject tertulis.
4. Tidak ada klaim lisensi/versi upstream tanpa sumber primer yang
   diverifikasi pada fase risetnya.
5. Fase selesai hanya jika artefak bukti §45 benar-benar ada di repo
   (laporan bench, log sanitizer, tabel paritas, dsb.).

## 8. Risiko utama

| Risiko | Dampak | Mitigasi dalam rencana |
|---|---|---|
| Native UB hanya muncul di target non-dev (Windows/macOS) | Crash/korupsi di satu OS | CI matrix 8 target dengan sanitizer per host (NCC-00/13) |
| Duplikasi implementasi Rust vs C/C++ drift | Hasil berbeda antar permukaan | Differential test wajib per kernel; satu yang jadi referensi dinyatakan eksplisit |
| Biaya audit C++ menelan manfaat | Kernel lambat diadopsi "karena sudah ada" | Gerbang benchmark NCC-13: tidak menang → tidak diadopsi |
| Python sidecar menjadi celah | Eksekusi di luar policy | Sidecar di belakang `scripting` policy + sandbox OS; spike PyO3 hanya jika lolos threat review |
| Lisensi komponen native tidak kompatibel | Blokir distribusi | Riset lisensi adalah tugas eksplisit NCC-08/12/14, bukan asumsi |

## 9. Penelitian terbuka (belum diklaim)

Item berikut **sengaja** belum ditetapkan dan menjadi research task di
fasenya masing-masing:

1. cc vs CMake sebagai build owner jangka panjang (NCC-00 spike).
2. Keputusan `cxx` vs C ABI polos per crate native (NCC-01, ADR-0013).
3. Peran Capstone/iced-x86 di sisi C++ dan pin versinya (NCC-08).
4. Engine instrumentasi setara Frida: lisensi, ukuran, dan model ancaman
   (NCC-09).
5. Python: sidecar subprocess vs PyO3 in-process; model sandbox per OS
   (NCC-10).
6. Inference AI lokal: ONNX Runtime, llama.cpp/GGUF, atau tetap
   provider-API-only — termasuk asal-usul model dan lisensinya (NCC-12).
7. Kebijakan linking statis/dinamis per OS dan signing library native
   (NCC-14).
8. Backend GPU mana saja yang layak didukung (WGSL/WebGPU vs CUDA vs
   Vulkan compute vs Metal vs DirectCompute vs OpenCL), termasuk lisensi
   toolchain (mis. CUDA Toolkit) dan ketersediaan driver di CI (NCC-15).
9. Strategi dispatch SIMD CPU (AVX2/AVX-512/NEON/SVE) dan batas ukurannya
   terhadap transfer overhead GPU (NCC-15).

---

## 10. Detail fase

### NCC-00 — Build ownership & toolchain native

**Tujuan:** satu cara yang dapat direproduksi untuk mengompilasi semua TU
`.c`/`.cpp` di ketiga OS host CI, dengan sanitizer dan kontrol simbol.

| Subfase | Tugas |
|---|---|
| 00.01 | Spike `cc` vs CMake pada TU yang ada (`ravel_probe.cpp`, `ravel_crc32.c`): waktu build, kualitas warning, dukungan `cargo` rerun-if-changed, cross-check hasil. Keputusan ditulis sebagai ADR amandemen ADR-0013. |
| 00.02 | Profil kompilasi wajib per bahasa: C11/C17, `-Wall -Wextra -Werror` (atau setara MSVC `/W4 /WX`), C++17+ dengan exceptions/RTTI mati untuk TU kernel. |
| 00.03 | Kontrol simbol ekspor: hanya simbol di header yang diekspor (version script / export map per OS); test yang gagal jika simbol tak terdaftar bocor. |
| 00.04 | CI sanitizer: job ASan+UBSan (Linux), job Windows (`/RTC` + ASan MSVC bila tersedia — ketersediaan diverifikasi sebagai research task), job macOS (clang ASan). Semua job wajib pada PR yang menyentuh `native/`. |
| 00.05 | Standalone build check: setiap TU dapat dikompilasi di luar cargo (`cc -c`) sebagai bukti file benar-benar mandiri, bukan artefak string Rust. |

**Deliverable:** ADR build ownership, CI jobs hijau pada 3 host, daftar
simbol ekspor terverifikasi. **Gerbang:** PR native tanpa log sanitizer
hijau tidak merge.

### NCC-01 — Kontrak C ABI v2

**Tujuan:** formalisasi §2 di atas menjadi header-first contract yang
diuji, berlaku untuk semua TU berikutnya.

| Subfase | Tugas |
|---|---|
| 01.01 | Header bersama per crate native: semua deklarasi dalam satu `.h`, kompatibel C11 dan C++17, tanpa tipe non-plain di permukaan. |
| 01.02 | Tabel error code per fungsi (0 / positif khusus / negatif kontrak) + mapping Rust typed di setiap wrapper; test untuk setiap kode negatif yang dapat dipicu. |
| 01.03 | Aturan kepemilikan & thread-safety tertulis per fungsi di header (komentar kontrak), diverifikasi test konkuren untuk fungsi stateless. |
| 01.04 | ABI versioning: `*_abi_version()` per TU, kebijakan bump, test kompatibilitas bahwa wrapper menolak versi tak dikenal dengan error typed (bukan crash). |
| 01.05 | Keputusan `cxx` vs C ABI polos per crate (amandemen ADR-0013 bila perlu): kriteria = kebutuhan tipe kaya-string di permukaan vs biaya audit. Default tetap C ABI polos seperti SPIKE-6…9. |

**Deliverable:** header v2 untuk probe yang ada + contract test suite.
**Gerbang:** setiap fungsi tanpa entri tabel error/thread-safety ditolak
review.

### NCC-02 — Kernel C: primitif byte

**Tujuan:** primitif paling stabil sebagai `.c` file-asli, satu per satu
dengan gerbang parity+bench yang sama.

| Subfase | Tugas |
|---|---|
| 02.01 | CRC-32 IEEE (sudah ada): slicing-by-1 table-driven, tanpa runtime init. Pertahankan sebagai referensi pola TU C. |
| 02.02 | Adler-32 dan FNV-1a 32/64 sebagai TU C terpisah atau gabungan `ravel_hash.c` — keputusan per file dicatat dengan alasan auditability. |
| 02.03 | Histogram byte (256 bucket, counter 64-bit) untuk entropi & klasifikasi: output array caller-provided. |
| 02.04 | String extraction scan (ASCII + UTF-16LE) dengan batas panjang & jumlah yang diteruskan caller dan diverifikasi ulang di C. |
| 02.05 | SHA-256: **research task** — implementasi sendiri vs memakai provider OS vs tetap di RustCrypto. Tidak ada implementasi kriptografi buatan sendiri tanpa audit (lihat NCC-14). |

**Gerbang per kernel:** parity vs referensi Rust pada corpus bernama
(fixture ELF/PE/Mach-O + data sintetis), bench dev + CI, ASan/UBSan hijau.
Kernel yang kalah bench tetap boleh ada sebagai *referensi silang* hanya
jika tertulis begitu; selain itu ditolak.

### NCC-03 — Kernel C++: pencarian & pencocokan pola

| Subfase | Tugas |
|---|---|
| 03.01 | Boyer-Moore-Horspool single-pattern (sudah ada di probe). Ekstensi: pencarian semua kemunculan dengan cap jumlah hasil dari caller. |
| 03.02 | Aho-Corasick multi-pattern untuk signature scanning (banyak needle, satu pass) dengan batas total state yang diverifikasi. |
| 03.03 | Engine YARA-subset di atas NCC-03.02: pack deklaratif dari `binary-intelligence` diterjemahkan ke struktur C++ sekali per scan; tidak ada kompilasi rule menjadi kode. |
| 03.04 | Case-insensitive matching dengan tabel fold yang eksplisit (ASCII saja di v1; Unicode folding adalah research task terpisah). |

**Gerbang:** differential test vs implementasi Rust `binary-intelligence`
pada pack fixture yang sama; perbedaan hasil = blocker.

### NCC-04 — Kernel C++: entropi & klasifikasi section

| Subfase | Tugas |
|---|---|
| 04.01 | Entropi Shannon per buffer (sudah ada) + varian per-window bergeser untuk klasifikasi region (cap jumlah window). |
| 04.02 | Klasifikasi section dari histogram: sinyal packer/kompresi/enkripsi sebagai *indikator* — tetap bukan verdict (PLAN-1 §16.03, confidence rendah untuk entropi tinggi saja). |
| 04.03 | Konsumsi hasil dari `app-services` dengan provenance kernel (nama + versi ABI) tercatat di report. |

### NCC-05 — Native diff & fingerprint

| Subfase | Tugas |
|---|---|
| 05.01 | Hashing cepat struktur fungsi (token sequence + CFG edges) di C++ untuk mempercepat `binary-diff` pada pasangan besar, dengan cap input yang sama seperti engine Rust. |
| 05.02 | Relocation-invariant fingerprint hashing (multiset token + edge set) mendukung matching NCC fase-16 yang sudah ada, diverifikasi pada golden yang sama. |
| 05.03 | **Research task:** kesetaraan struktural tingkat lebih tinggi (graph hashing) — hanya naik ke implementasi bila ada contoh nyata yang gagal di fingerprint saat ini. |

### NCC-06 — Native decompiler passes (C++)

Mengacu pada decompiler native Rust yang sudah ada (`decompiler-native`):
bagian yang berat dan murni (simplifikasi ekspresi, constant folding
massal, structuring regions) boleh dipindah ke C++ **inkremental**, satu
pass per langkah, bukan rewrite total.

| Subfase | Tugas |
|---|---|
| 06.01 | Representasi IR melewati ABI: serialisasi datar (bukan pointer ke objek Rust/C++ lintas batas) dengan versi skema eksplisit. |
| 06.02 | Pass 1 — constant folding & simplifikasi aljabrik di C++ dengan differential test terhadap output Rust pada corpus fungsi fixture yang sama. |
| 06.03 | Pass 2 — structuring (region → if/loops) di C++ hanya bila 06.02 lolos gerbang kualitas diff (sama atau lebih baik, tidak pernah lebih buruk tanpa waiver tertulis). |
| 06.04 | Source-map dan provenance per hasil tetap wajib; output tanpa source map tidak naik ke UI. |

### NCC-07 — Native graph engine

| Subfase | Tugas |
|---|---|
| 07.01 | Data-prep graf besar di C++: CSR (compressed sparse row) dari CFG/call-graph untuk layout & pencarian jalur, dengan cap node/edge dari caller. |
| 07.02 | Layout deterministik (seed tetap) untuk block graph besar; hasil diuji deterministik lintas run dan lintas OS (byte-for-byte pada fixture kecil). |
| 07.03 | Decimation data untuk renderer: agregasi node mirip-collapse dilakukan native, UI hanya menggambar hasil — batas render di UI tetap otoritas Rust/TS. |

### NCC-08 — Native disassembly support (keputusan, bukan asumsi)

| Subfase | Tugas |
|---|---|
| 08.01 | **Research task:** riset primer peran Capstone (lisensi, pin versi, cakupan arsitektur) vs iced-x86 yang sudah dipakai Rust. Tidak ada klaim versi di dokumen ini sampai riset selesai. |
| 08.02 | Differential decoder fuzz: input byte acak ke decoder Rust dan (bila diadopsi) C/C++, hanya panjang/mnemonic/flow dibandingkan; perbedaan diverifikasi manual sebelum salah satu dinyatakan benar. |
| 08.03 | Jalur dukungan hanya untuk arsitektur yang decoder Rust-nya belum meng-cover, dan hanya dengan corpus golden per arsitektur. |

### NCC-09 — Native instrumentation & debug helpers

Helper C++ untuk backend debugging/instrumentasi, **selalu** di belakang
consent + sandbox `debugger-core`/`sandbox-manager` (PLAN-1 PHASE-15).
Tidak ada jalur eksekusi kode target tanpa consent record yang persis.

| Subfase | Tugas |
|---|---|
| 09.01 | **Research task:** evaluasi engine instrumentasi setara Frida (lisensi, ukuran, permukaan API, model ancaman proses target). Keputusan adopt/reject tertulis. |
| 09.02 | Helper `ptrace` (Linux) / Debug API (Windows) / Mach VM (macOS) sebagai TU C++ terpisah per OS di belakang trait `DebuggerBackend` yang sudah ada; capability matrix tetap jujur per sel teruji. |
| 09.03 | Event jantung: helper hanya menghasilkan data event terstruktur; keputusan menampilkan/menyimpan tetap di Rust. |

---

### NCC-10 — Python automation stack

**Tujuan:** Python sebagai permukaan automation kelas satu yang **setara**
dengan MCP/UI di atas `app-services`, bukan pintu belakang.

| Subfase | Tugas |
|---|---|
| 10.01 | **Spike keputusan:** sidecar subprocess (JSON-RPC over stdio, proses terpisah) vs PyO3 in-process. Kriteria: isolasi crash, model sandbox per OS, biaya packaging, kemudahan audit. Hasil = ADR. |
| 10.02 | API Python tipis di atas service yang sama: satu modul per domain (project, image, disassembly, diff, intelligence, cases), semua panggilan melewati validasi `scripting` policy (allowlist, cap, redaksi, status terminal). |
| 10.03 | Sandbox per OS untuk runner: Linux (seccomp + namespace bila tersedia), Windows (Job Objects + restricted token), macOS (sandbox-exec profile / entitlement). Ketersediaan tiap mekanisme diverifikasi per target — yang belum terverifikasi tetap `NotAssessed` di UI. |
| 10.04 | Cookbook: contoh script nyata untuk alur analis umum (import→disasm→diff→report), masing-masing dijalankan di CI terhadap fixture, bukan sekadar contoh teks. |

**Gerbang:** script yang mencoba FS/network di luar policy gagal dengan
status `Denied` terbukti oleh test (runner tidak pernah terpanggil);
secret pada output ter-redaksi; timeout menghasilkan status `TimedOut`.

### NCC-11 — MCP AI full-stack & paritas

| Subfase | Tugas |
|---|---|
| 11.01 | Tabel paritas MCP ↔ Python ↔ UI per operasi, digenerate/dijaga oleh test: operasi tanpa pasangan di satu permukaan ditandai eksplisit dengan alasan. |
| 11.02 | Setiap tool MCP yang berat (diff, intelligence, pseudocode) membuktikan jalur native-nya: provenance kernel tercatat di hasil/audit; tier gate tetap di Rust. |
| 11.03 | Conformance: OpenCode + satu MCP client generik kedua menjalankan suite yang sama; laporan conformance diregenerasi per rilis (lanjutan PLAN-1 PHASE-13.04). |
| 11.04 | AI agents memakai service facade saja: evidence pack dari investigator menyertakan provenance native bila kernel dipakai; klaim tanpa provenance tidak menjadi finding (lanjutan PHASE-14). |

### NCC-12 — Native AI support (semua spike-gated)

Tidak ada klaim "AI native" tanpa bukti pada subfase ini. Urutan riset:

| Subfase | Tugas |
|---|---|
| 12.01 | **Research task:** evaluasi ONNX Runtime (CPU inference untuk model klasifikasi/embeding kecil): lisensi, ukuran, ketersediaan 8 target, model ancaman input. |
| 12.02 | **Research task:** evaluasi llama.cpp/GGUF untuk inference LLM lokal: asal-usul model, lisensi model per model, kebutuhan hardware minimum, kualitas output pada tugas RE bernama (bukan demo umum). |
| 12.03 | Tokenisasi & embedding di C++ hanya bila 12.01/12.02 menghasilkan adopsi; tokenizer harus deterministik dan teruji terhadap referensi. |
| 12.04 | Disclosure: model lokal apa pun yang diekspos UI wajib menampilkan nama model, sumber, dan status "lokal"; tidak ada klaim kemampuan model tanpa eval suite (lanjutan PHASE-14.04). |

**Gerbang:** tidak ada dependensi inference yang masuk lockfile sebelum
12.01/12.02 selesai dengan keputusan tertulis.

### NCC-13 — Performance, fuzz & differential campaigns

| Subfase | Tugas |
|---|---|
| 13.01 | Budget CI per kernel: baseline JSON pada profil referensi, median multi-run; regresi di atas toleransi = blocker merge (lanjutan PHASE-18, termasuk aturan ≥3 sampel). |
| 13.02 | Fuzz campaign terjadwal: libFuzzer/AFL++ untuk setiap TU yang mem-parsing input tak tepercaya (mulai dari yang ada di NCC-02/03), bug hasil fuzz masuk triage dengan SLA tertulis. |
| 13.03 | Differential corpus lintas implementasi (Rust vs C vs C++) per kernel: hasil harus identik pada corpus; perbedaan disengketakan secara manual dan salah satu dinyatakan salah sebelum merge. |
| 13.04 | Stress: input raksasa/malformed (zip-bomb-style untuk bytes, needle raksasa, graf jutaan node) — semua dibatasi cap dan gagal dengan error typed, tidak hang/OOM. |

### NCC-14 — Packaging, governance & audit native

| Subfase | Tugas |
|---|---|
| 14.01 | Linking per OS: keputusan statis/dinamis per target (Windows/macOS/Linux), daftar runtime yang wajib ikut terbawa, dan bukti clean-room install (tidak ada kebocoran library dev). |
| 14.02 | SBOM native: setiap TU/komponen eksternal beserta versi ter-pin, hash, dan lisensi terverifikasi; komponen tanpa lisensi terverifikasi tidak boleh masuk rilis. |
| 14.03 | Signing: library native ikut ditandatangani bersama artefak utama per OS; verifikasi tanda tangan adalah gate rilis (lanjutan PHASE-19). |
| 14.04 | Kebijakan ABI semver: versi TU, aturan bump, masa hidup simbol lama, dan proses deprecate yang diuji kompatibilitasnya. |
| 14.05 | Checklist review PR native: sanitizer log, parity test, bench diff, tabel error/thread-safety terisi, tidak ada alokasi tak terbatas, tidak ada exception/RTTI di TU kernel. |

### NCC-15 — GPU & CPU acceleration (semua bahasa akselerasi langsung)

**Tujuan:** kernel berat dapat berjalan di GPU bila perangkat mendukung,
dengan **fallback CPU yang selalu ada dan selalu benar**. GPU adalah
akselerator opsional, tidak pernah syarat. Bahasa dan jalur yang direncanakan:

| Jalur | Bahasa/file asli | Peran | Status keputusan |
|---|---|---|---|
| CPU SIMD | intrinsics di `.c`/`.cpp` (AVX2/AVX-512 x86, NEON/SVE ARM) + runtime dispatch | Akselerasi utama di semua mesin modern | Wajib dievaluasi per kernel (NCC-15.02) |
| WGSL / WebGPU | file `.wgsl` + host Rust (`wgpu`) native (Vulkan/Metal/D3D12 di bawahnya) | Jalur GPU portabel utama: satu shader untuk semua OS | Spike dulu (15.03) |
| CUDA | file `.cu` (nvcc) | Akselerasi maksimum di GPU NVIDIA (Linux/Windows) | Spike opsional; tidak pernah wajib |
| Vulkan compute | GLSL/HLSL compute → SPIR-V (toolchain diverifikasi di riset) | Alternatif kontrol penuh di Vulkan | Spike hanya bila WGSL tidak cukup |
| Metal | `.metal` lewat bridge macOS | Akses penuh GPU Apple | Spike hanya bila WGSL/WebGPU terbukti kurang di macOS |
| DirectCompute | HLSL compute (Windows) | Akselerasi Windows legacy | Prioritas terakhir; spike hanya dengan justifikasi tertulis |
| OpenCL | OpenCL C | Portabel lawas | **Research task** — status ekosistemnya diverifikasi dulu; kandidat terlemah |

Hierarki adopsi yang direncanakan: **CPU SIMD → WGSL → (CUDA | Vulkan |
Metal) hanya dengan bukti**. Setiap backend tambahan harus membayar
biaya auditnya sendiri (shader adalah kode: di-review, di-fuzz sebisa
mungkin, dan diuji determinismenya).

| Subfase | Tugas |
|---|---|
| 15.01 | Capability probe perangkat: vendor, device, driver, feature/limit compute, dan jalur fallback yang dipilih — dicatat sebagai data, ditampilkan apa adanya di UI (nihil klaim "GPU accelerated" tanpa probe). |
| 15.02 | Dispatch SIMD CPU: deteksi fitur runtime (CPUID di x86, HWCAP di ARM), fungsi berversi per ISA dengan fallback skalar; hasil semua versi wajib identik pada tes parity. |
| 15.03 | Spike WGSL: satu kernel nyata (histogram entropi per-window) sebagai compute shader; ukur overhead transfer PCIe/unified-memory vs CPU SIMD pada input kecil–raksasa; tetapkan ambang ukuran di mana GPU menang. |
| 15.04 | Kernel GPU prioritas hanya setelah 15.03: (a) histogram/entropi massal, (b) pemindaian substring multi-pola (Aho-Corasick paralel), (c) iterasi layout graf. Setiap kernel GPU punya padanan CPU yang menjadi referensi kebenaran. |
| 15.05 | Spike CUDA `.cu` hanya bila target pengguna nyata membutuhkan NVIDIA (mis. inference lokal NCC-12) — termasuk keputusan lisensi toolchain dan strategi CI tanpa GPU (compile-check saja ditandai jujur sebagai *belum teruji runtime*). |
| 15.06 | Determinisme lintas backend: reduksi floating-point dilarang untuk hasil yang dibandingkan lintas device; gunakan reduksi integer/fixed-point (mis. histogram) atau terima toleransi tertulis per kernel. |
| 15.07 | Ketahanan: dispatch di-chunk agar di bawah watchdog driver (mis. batas waktu GPU Windows), timeout = fallback CPU + tercatat di log, bukan crash. Shader crash = proses host selamat (isolasi device-loss ditangani sebagai error typed). |

**Gerbang:** hasil kernel GPU identik dengan referensi CPU pada corpus
fixture (kecuali toleransi tertulis 15.06); mesin tanpa GPU tetap lulus
seluruh suite lewat CPU; tidak ada pengukuran "GPU menang" tanpa menyebut
ukuran input, perangkat, dan driver-nya.

## 11. Dekomposisi atomik (ringkas)

| Fase | Tugas atomik kunci | Artefak bukti | Gerbang |
|---|---|---|---|
| NCC-00 | Spike cc vs CMake · profil warning · export-symbol control · sanitizer CI 3 host · standalone compile check | ADR + log CI | PR native tanpa sanitizer hijau ditolak |
| NCC-01 | Header v2 · tabel error · thread/ownership contract · ABI versioning · keputusan cxx vs C ABI | Contract test suite | Fungsi tanpa kontrak lengkap ditolak review |
| NCC-02 | CRC32, Adler/FNV, histogram, string scan (C); SHA-256 research | Parity + bench JSON per kernel | Kalah bench dari Rust → tidak diadopsi |
| NCC-03 | BMH multi-occurrence, Aho-Corasick, engine YARA-subset | Differential vs Rust pack fixture | Perbedaan hasil = blocker |
| NCC-04 | Entropi windowed, klasifikasi section, provenance di report | Report dengan provenance kernel | Entropi saja = confidence rendah saja |
| NCC-05 | Fingerprint hashing C++, golden relokasi | Diff goldens | Relocated-exact terbukti; ambigu tidak ditebak |
| NCC-06 | IR serialization v1, folding C++, structuring C++ (bila lolos) | Differential decompile corpus | Kualitas tidak pernah turun tanpa waiver |
| NCC-07 | CSR graf, layout deterministik, decimation data | Fixture determinisme lintas OS | Layout byte-identik pada fixture kecil |
| NCC-08 | Riset Capstone/iced-x86 peran C++, decoder differential fuzz | Laporan riset + corpus | Tanpa lisensi terverifikasi tidak ada adopsi |
| NCC-09 | Riset engine instrumentasi; helper ptrace/DebugAPI/Mach di balik consent | Capability matrix teruji per sel | Tanpa consent persis, backend tidak terpanggil (test doubles) |
| NCC-10 | Spike sidecar vs PyO3; API Python; sandbox per OS; cookbook CI | ADR + smoke cookbook | Denied script tidak pernah mencapai runner |
| NCC-11 | Tabel paritas MCP↔Python↔UI; provenance native di tool berat; conformance 2 client | Laporan conformance | Kedua client hijau pada build yang sama |
| NCC-12 | Riset ONNX/GGUF/tokenizer; disclosure model lokal | Laporan riset per opsi | Tidak ada dependensi inference sebelum keputusan |
| NCC-13 | Budget CI per kernel; fuzz terjadwal; differential corpus; stress caps | Bench JSON + laporan fuzz | Regresi bench = blocker merge |
| NCC-14 | Linking per OS; SBOM native; signing; ABI semver; review checklist | SBOM + log verifikasi | Komponen tanpa lisensi terverifikasi tidak rilis |
| NCC-15 | Probe GPU/CPU · dispatch SIMD · kernel WGSL (histogram/scan/layout) · spike CUDA/Vulkan/Metal/DirectCompute · fallback CPU | Matriks kapabilitas device + bench per backend | Hasil identik lintas backend pada fixture; tanpa GPU terdeteksi tetap jalan di CPU |

## 12. Kriteria penerimaan dokumen ini

Rencana ini dianggap terlaksana untuk suatu fase hanya bila seluruhnya benar:

1. Kode native ada sebagai file `.c`/`.cpp`/`.h` yang ter-commit (bukan string).
2. Parity test terhadap referensi Rust hijau pada corpus bernama.
3. Bench tercatat dan, untuk adopsi produksi, menang dari referensi Rust
   pada profil referensi (atau tertulis sebagai referensi silang).
4. ASan/UBSan hijau di CI untuk TU yang disentuh.
5. Provenance kernel muncul di permukaan yang mengonsumsinya (report/UI/audit).
6. Tier klaim di roadmap/status sesuai bukti di atas — tidak lebih.
7. Untuk jalur GPU: hasil identik dengan referensi CPU pada corpus
   (atau dalam toleransi tertulis), jalur aktual tercatat per hasil,
   dan mesin tanpa GPU tetap lulus penuh lewat fallback CPU.

## 13. Hubungan dengan PLAN-1

- PLAN-1 tetap dokumen induk: arsitektur Rust, keamanan, fase, dan gerbang
  rilisnya tidak berubah oleh dokumen ini.
- Dokumen ini memperdalam PLAN-1 §13–§14 (native boundaries), PHASE-04
  (seam), PHASE-14 (AI), PHASE-17 (ecosystem), PHASE-18 (perf/security),
  dan PHASE-19 (packaging) untuk sisi C/C++ dan Python.
- Jika spike di NCC-00/01/08/10/12 menghasilkan keputusan yang bertentangan
  dengan ADR-0013/0014 yang ada, ADR baru yang menang dan dokumen ini
  diamandemen pada commit yang sama.

## 14. Arsitektur akselerasi GPU/CPU (detail NCC-15)

### 14.1 Prinsip

1. **CPU adalah kebenaran, GPU adalah akselerator.** Setiap kernel GPU
   wajib punya padanan CPU (Rust atau C/C++ SIMD) yang menjadi referensi
   hasil. Bila keduanya tidak tersedia, kernel tidak dibuat.
2. **Tidak ada GPU, tidak ada masalah.** Seluruh suite dan alur pengguna
   harus berfungsi penuh di mesin tanpa GPU diskrit (termasuk CI
   headless). UI menampilkan jalur yang benar-benar dipakai
   (`cpu-scalar`, `cpu-simd`, `gpu-wgsl`, `gpu-cuda`, …) dari probe,
   bukan dari tebakan.
3. **Ukuran menentukan backend.** Overhead transfer dan inisialisasi
   membuat GPU kalah pada input kecil. Ambang per kernel diukur (15.03)
   dan ditulis sebagai konstanta bernama dengan asal-usul bench-nya.
4. **Shader adalah kode native.** File `.wgsl`/`.cu`/`.metal`/HLSL
   disimpan sebagai file asli di repo, di-review seperti `.cpp`, dan
   tunduk pada aturan yang sama: batas kerja eksplisit, tanpa akses
   filesystem/jaringan, hasil hanya lewat buffer output.

### 14.2 Kandidat kernel per backend

| Kernel | CPU SIMD | WGSL | CUDA (spike) | Catatan determinisme |
|---|---|---|---|---|
| Histogram/entropi per-window | Ya (NCC-04) | Ya — workgroup reduction integer | Bila 15.05 diadopsi | Histogram integer → deterministik penuh |
| CRC32/hash massal | Ya | Jarang menang (transfer > manfaat) | Jarang | Diukur dulu; default tetap CPU |
| Aho-Corasick multi-pattern | Ya (NCC-03) | Ya untuk file besar | Bila perlu | Hasil = himpunan offset; urutan dinormalisasi |
| BMH/substring tunggal | Ya | Hanya file sangat besar | — | Ambang dari bench 15.03 |
| Layout/iterasi graf | Terbatas | Ya (iterasi floating-point) | Bila perlu | Toleransi numerik tertulis; seed tetap |
| Embedding/inference kecil | Bergantung NCC-12 | Bergantung runtime | Bergantung NCC-12 | Di luar kernel RE murni; ikuti gerbang NCC-12 |

### 14.3 Model dispatch

```text
caller (Rust service)
   │  buffer + caps + preferensi
   ▼
dispatcher (Rust, pemilik keputusan)
   ├─ ukuran < ambang kernel ──────────────▶ CPU scalar/SIMD (C/C++)
   ├─ GPU terprobe & ukuran ≥ ambang ──────▶ WGSL (atau CUDA bila teradopsi)
   │                                            │ gagal/timeout/device-loss
   │                                            ▼
   └─ fallback otomatis ──────────────────▶ CPU (+ catatan jalur di hasil)
```

Keputusan dispatch adalah data yang dapat diaudit: hasil kernel mencatat
`{kernel, backend, device?, abi_version, input_digest}`.

### 14.4 Batasan keras

- Tidak ada dispatch GPU untuk input di bawah ambang terukur.
- Satu dispatch dibatasi kerja dan waktu; chunking wajib untuk pekerjaan
  besar agar tidak melanggar watchdog driver.
- Shader hanya berasal dari dalam repo (file ter-commit). Tidak ada
  kompilasi shader dari input pengguna.
- Backend GPU per-OS yang belum teruji runtime ditandai
  `NotAssessed` — compile-check CI tidak pernah cukup untuk klaim
  "berjalan di GPU X".

### 14.5 Kriteria adopsi backend tambahan

Backend di luar WGSL (CUDA, Vulkan compute, Metal, DirectCompute, OpenCL)
hanya diadopsi bila seluruhnya terpenuhi: (1) ada kebutuhan pengguna/
performa yang WGSL + CPU SIMD tidak penuhi, tertulis; (2) lisensi
toolchain terverifikasi dari sumber primer; (3) ada mesin uji nyata
(bukan hanya compile-check) untuk klaim runtime; (4) biaya CI dan
packaging tercatat. Jika tidak, backend tetap CPU/WGSL.

---

*Dokumen ini dibuat sebagai rencana kerja. Ia tidak mengklaim fitur apa pun
sudah selesai; status implementasi selalu mengikuti `docs/roadmap-status.md`.*
