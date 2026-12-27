# Custom SQL Highlighting untuk OpenIDEA

**`openidea.custom-sql`** — pewarnaan sintaks khusus untuk file `.sql` di OpenIDEA:
**tabel/alias berwarna emas, kolom merah, pemanggilan fungsi biru**, di atas warna bawaan
grammar untuk keyword, string, dan angka. Plugin berjalan sepenuhnya di dalam WASM — tanpa
LSP, tanpa dependensi eksternal, tanpa mengambil alih bahasa `sql`.

Hasil yang dituju (tema `one-dark-pro-night-flat`):

| Sebelum (grammar bawaan) | Sesudah (plugin ini) |
| --- | --- |
| ![aktual](img/aktual.jpg) | ![harapan](img/harapan.jpg) |

---

## Masalah yang diselesaikan

Grammar SQL bawaan OpenIDEA hanya bisa membedakan keyword, string, angka, dan komentar.
Identifikasi biasa — nama tabel, alias, kolom, fungsi — semuanya mendapat warna yang sama,
sehingga query panjang sulit dibaca. Plugin ini menambahkan lapisan **semantic tokens** yang
mengenali identifier tersebut dan mewarnainya secara khusus, tanpa mengganggu fitur SQL Tools
bawaan (console database, eksekusi statement, LSP `sqls`).

## Fitur

- **Tabel / alias / CTE** → emas (`--syn-type`, `#e5c07b`)
- **Kolom** → merah (`--syn-global`, `#e06c75`) — modifier `global` juga menjaga kolom
  tidak ikut ter-warna rainbow untuk variabel lokal
- **Pemanggilan fungsi** → biru (`--syn-function-call`, `#61afef`)
- **Keyword, string, angka, komentar, operator** → tetap dari grammar bawaan
  (ungu / hijau / oranye, dll. — ikut tema aktif Anda)
- **Tidak butuh capability izin** — host meminta token pada setiap edit, tanpa dialog
  persetujuan izin tambahan
- **SQL Tools tetap hidup** — plugin ini *tidak* mengklaim bahasa `sql`, jadi console,
  aksi **Execute SQL Statement**, dan sqls tetap bekerja seperti biasa
- Lexer SQL bersama (`crates/sql-core`) juga menyediakan kategori highlight, outline
  per-statement, dan folding (komentar blok + kurung berpasangan) untuk pemakaian lain

## Cara kerja

```
file .sql dibuka
   │
   ├─ grammar bawaan (Lezer) ──→ keyword, string, angka, komentar
   │        tetap memegang bahasa "sql" → SQL Tools aktif
   │
   └─ openidea.custom-sql (provider semantic-tokens)
            └─ lex_sql() → Type / Variable / FunctionCall
                 └─ token LSP: type | variable+global | function
                      └─ dimerge host di atas warna grammar
```

Klasifikasi dilakukan oleh lexer di `crates/sql-core`, bukan oleh regex — jadi string,
komentar, dan kata di dalam string tidak salah terwarna.

---

## Prasyarat

- **OpenIDEA ≥ 1.22** (dikembangkan dan diuji di 0.1.63, plugin API 1.23)
- **Rust** dengan target `wasm32-wasip2` (dipasang otomatis oleh `scripts/build.sh`)
- CLI **`openidea-plugin`**
  (`cargo install --locked --git https://github.com/l0ng-ai/openidea ide-host --bin openidea-plugin`)

## Instalasi

### 1. Bangun paketnya

```sh
cd openidea-sql
./scripts/build.sh        # cargo build wasm32-wasip2 + openidea-plugin check
```

### 2. Pasang di OpenIDEA

1. Buka **Settings › Plugins › ⚙ (gear) › Install Plugin from Package File…**
2. Pilih paket `openidea.custom-sql-0.1.0.oiplugin` di root repo ini.
   Paket yang sudah ada **sudah ditandatangani** dengan publisher `openidea`.
3. Buka file `.sql` apa pun (termasuk console database) — pewarnaan langsung aktif,
   tanpa restart.

### Mode pengembangan (memuat folder langsung tanpa install)

```sh
openidea-plugin link plugins/sql    # host memuat folder ini & hot-reload saat file berubah
openidea-plugin links               # daftar folder yang sedang di-link
openidea-plugin unlink plugins/sql  # berhenti memuat folder ini
```

Perubahan `plugin.toml` atau `dist/plugin.wasm` langsung dipick-up host
(log: `reloaded after a file change plugin=openidea.custom-sql`).

## Penggunaan sehari-hari

- **Mewarnai** — cukup buka/edit file `.sql`. Host memanggil provider `semantic-tokens`
  pada setiap perubahan teks; tidak ada tombol atau perintah khusus.
- **SQL Tools** — tetap dipakai seperti biasa: buka console database, tulis query, jalankan
  dengan gutter **Run** atau aksi **Execute SQL Statement** (category *Tools*), lihat hasil di
  panel bawah. Tidak ada konfigurasi tambahan.
- **Memverifikasi plugin aktif** — lihat log sesi berjalan:

  ```sh
  grep "custom-sql" ~/Library/Logs/ai.l0ng.openidea/openidea.$(date +%F).log | tail
  ```

  Harus muncul `custom-sql: activated` lalu
  `custom-sql: semantic-tokens lang=sql … tokens=N` saat file `.sql` dibuka.
  Perhatikan bahasanya **`sql`** — munculnya `sql-custom` berarti ada plugin lain yang
  mengklaim `.sql` dan SQL Tools bisa mati.
- **Menyesuaikan warna** — warna mengikuti token tema (`--syn-type`, `--syn-global`,
  `--syn-function-call`). Ganti tema OpenIDEA dan warnanya ikut berubah.
- **Jika pewarnaan mati** — pastikan plugin tidak dinonaktifkan di
  **Settings › Plugins** (status bisa tersimpan di
  `~/Library/Application Support/ai.l0ng.openidea/plugins/state.json` → `disabled`).

## Pengembangan

Struktur repo:

```
openidea-sql/
├── Cargo.toml              # workspace: sql-core + plugin
├── crates/sql-core/        # lexer SQL bersama (kategorisasi token + unit test)
├── plugins/sql/
│   ├── plugin.toml         # manifest: activation + provider semantic-tokens
│   ├── src/lib.rs          # semantic_roles(), export semantic-tokens, syntax provider
│   └── dist/plugin.wasm    # hasil build (ter-commit supaya link langsung jalan)
├── scripts/build.sh        # build + check
├── img/                    # screenshot sebelum/sesudah
└── openidea.custom-sql-0.1.0.oiplugin   # paket siap install (signed)
```

Perintah berguna:

```sh
cargo test                              # unit test lexer + plugin
./scripts/build.sh                      # build wasm + openidea-plugin check
openidea-plugin pack plugins/sql --key ../.keys/openidea.key --publisher openidea
```

Aturan klasifikasi ada di `semantic_roles()` (`plugins/sql/src/lib.rs`):

| Kategori lexer | Token LSP | Warna tema |
| --- | --- | --- |
| `Type` (tabel, alias, CTE) | `type` | emas |
| `Variable` (kolom) | `variable` + modifier `global` | merah |
| `FunctionCall` | `function` | biru |

Menambah kategori baru = tambah arm di `semantic_roles()` + kategori di
`crates/sql-core/src/lexer.rs`, lalu build ulang.

### Penandatanganan paket

Kunci privat publisher disimpan di `.keys/openidea.key` (**di-gitignore, jangan pernah
di-commit**). Publiknya:

```
vHPDsv8i7H1wyMQ5ug4nujy7xoEnmSkokhmDn68QczA=
```

Paket yang belum ditandatangani tetap bisa diinstall manual, tetapi diperlukan untuk
distribusi ke marketplace (hanya menerima paket signed dari publisher terdaftar).

## Troubleshooting

| Gejala | Penyebab / solusi |
| --- | --- |
| Warna tidak berubah setelah update | Plugin dinonaktifkan di Settings › Plugins, atau `state.json` masih menyimpan id di `disabled` |
| Log menunjukkan `lang=sql-custom` | Ada plugin lain yang mengklaim `.sql` → SQL Tools mati; nonaktifkan klaim bahasa tersebut |
| Eksekusi query gagal, log `Deny Public Network Access … code=47073` | Bukan plugin — Azure SQL menolak koneksi; atur firewall / *Deny Public Network Access = No* di Azure |
| `openidea-plugin: command not found` | `cargo install --locked --git https://github.com/l0ng-ai/openidea ide-host --bin openidea-plugin` |

## Lisensi

MIT
