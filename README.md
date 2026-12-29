<p align="center">
  <img src="assets/app-icon/hicolor/256x256/apps/io.github.andriyanto.warkah.png" alt="Ikon Warkah: selembar surat yang dilipat menjadi huruf W, berwarna hijau sage" width="128" height="128">
</p>

<h1 align="center">Warkah</h1>

<p align="center">
  Pengolah kata sumber terbuka untuk menulis dan mendesain dokumen.<br>
  Membuka dan menyimpan .docx, berjalan luring, tanpa akun, tanpa telemetri.
</p>

<p align="center">
  <img src="docs/images/warkah.png" alt="Warkah di Windows dengan tab Home terbuka di atas laporan berbahasa Indonesia yang memuat daftar isi. Panel AI Agent di kanan menampilkan perintah yang diizinkan dan jawaban agen." width="100%">
</p>

> **Rilis Warkah ada di [andriyanto/warkah-release](https://github.com/andriyanto/warkah-release/releases).**
> Warkah adalah nama baru WordKu sejak 26 Desember 2026. Rilis yang masih bernama WordKu (v1.1.0
> sampai v2.1.0) dan WordCraft (v1.0.0 sampai v1.0.2) ada di
> [andriyanto/wordku-release](https://github.com/andriyanto/wordku-release/releases).

## Apa yang bisa dilakukan

- **Menulis.** Mengetik cepat dengan IME, AutoCorrect, tanda kutip pintar, daftar otomatis,
  cari dan ganti (juga dengan regex), urungkan dan ulangi.
- **Format.** Font, ukuran, tebal/miring/garis bawah, warna, sorotan, jarak huruf, Format Painter,
  perataan, indentasi (bisa diseret di penggaris), spasi, tab, border, dan shading paragraf.
- **Styles dan daftar.** Galeri Styles dengan pratinjau langsung, panel Styles, style set, tema;
  bullet, penomoran, dan daftar bertingkat.
- **Tabel.** Sisipkan dari kisi, gabung dan pecah sel, style tabel, baris judul yang berulang di
  tiap halaman, urutkan, rumus.
- **Halaman.** Margin, orientasi, ukuran kertas, kolom, pemisah halaman dan bagian, header dan
  footer, nomor halaman, watermark, border halaman, nomor baris, drop cap, pemenggalan kata.
- **Gambar dan diagram.** Gambar (ubah ukuran, potong, warnai ulang, hapus latar), kotak teks,
  dan lebih dari 80 bentuk dengan gagang untuk mengubah proporsinya; konektor yang menempel ke
  bentuk, berbelok menghindari bentuk lain, dan bisa diberi label; banyak gambar bisa dipilih,
  digeser, diratakan, diubah ukurannya, dan diputar bersama.
- **Referensi.** Daftar isi, catatan kaki dan akhir, sitasi dan daftar pustaka (APA, MLA,
  Chicago, IEEE), keterangan gambar, rujukan silang, indeks.
- **Tinjauan.** Ejaan dan tata bahasa, tesaurus, jumlah kata, komentar, lacak perubahan,
  bandingkan dokumen, batasi penyuntingan, pemeriksa aksesibilitas.
- **Surat massal.** Mail merge dari CSV, amplop, dan label.
- **Tampilan.** Print layout, web layout, draft, mode baca, zoom, panel Navigation, mode gelap.
  Antarmuka tersedia dalam bahasa Inggris dan puluhan bahasa lain; secara bawaan mengikuti bahasa
  sistem.
- **Berkas.** Membaca dan menulis .docx, .odt, .rtf, .html, .md, .tex dan .txt; membuka .doc
  97-2003; ekspor PDF dengan teks yang bisa dipilih, tautan, dan bookmark.

Gambaran jujur per bidang, termasuk yang belum ada, ada di [ROADMAP.md](ROADMAP.md) dan
[daftar fitur](docs/parity-checklist.md).

## Cara Warkah memperlakukan berkas Anda

- **Simpan dengan aman.** Berkas ditulis ke berkas sementara lebih dulu, lalu menggantikan yang
  lama. Kalau penyimpanan gagal, berkas asli tetap utuh.
- **Salinan pemulihan.** Dokumen yang belum disimpan dijaga dalam salinan pemulihan, dan bisa
  dibuka lagi setelah aplikasi tertutup tiba-tiba (**File › Recover**).
- **Bekerja luring.** Ejaan, tata bahasa, dan fitur lainnya berjalan tanpa internet. Gambar yang
  hanya ditautkan oleh dokumen tidak diunduh.

## Privasi

Warkah tidak punya akun, telemetri, analitik, atau laporan crash. Dokumen dan berkas log tetap di
komputer Anda, kecuali yang Anda minta dikerjakan oleh **AI Agent** (lihat di bawah).

Aplikasi hanya terhubung ke jaringan dalam keadaan berikut:

| Kapan | Ke mana | Apa yang dikirim |
|---|---|---|
| Setiap kali aplikasi desktop dimulai (kecuali versi Microsoft Store), dan saat memilih **Help ▸ Check for Updates** | GitHub (`api.github.com`): daftar rilis `andriyanto/warkah-release` (sampai versi 2.0.1: `andriyanto/warkah-release`) | Satu permintaan daftar itu. Tidak ada data tentang Anda, komputer, atau dokumen Anda. Seperti permintaan web lain, GitHub melihat alamat IP Anda. |
| Saat menekan **Download** di pemberitahuan pembaruan, atau **Help ▸ Download Latest…** | Peramban membuka halaman rilis di GitHub. Aplikasi tidak mengunduh atau memasang apa pun sendiri | Yang dikirim peramban Anda. |
| Saat mengeklik **Install** atau **Add a language…** untuk paket bahasa atau font. Unduhan mati sampai Anda melakukannya | GitHub (`github.com`, `raw.githubusercontent.com`) dan jsDelivr (`cdn.jsdelivr.net`) | Permintaan unduhan itu. |
| Saat mengirim permintaan ke **AI Agent** | Anthropic, lewat Claude Code milik Anda (atau layanan AI lain yang Anda atur di Claude Code) | Permintaan Anda, bagian dokumen yang dibaca agen, gambar jendela Warkah bila agen memintanya, dan berkas yang Anda lampirkan. |
| Saat menjalankan `warkah-cli transcribe` dengan `--download` | Hugging Face (`huggingface.co`) | Permintaan unduhan modelnya. Rekaman tidak dikirim. |
| Saat menekan **Download** untuk model suara di panel **AI Agent ▸ Transcribe Audio** | Hugging Face (`huggingface.co`) | Permintaan unduhan modelnya. Rekaman tidak dikirim. |
| Saat menekan **Install** atau **Update** di **AI Agent ▸ Notulen Offline** | GitHub (`github.com`, berkas rilis Ollama) dan pustaka model Ollama (`registry.ollama.ai`) | Permintaan unduhan mesin dan modelnya. Setelah terpasang, mesin hanya menjawab di komputer ini (`127.0.0.1`): rekaman, transkrip dan notulen tidak dikirim ke mana pun. |
| Saat mengeklik tautan di dokumen atau di Help | Peramban membuka alamatnya | Yang dikirim peramban Anda. |

Integrasi Zotero hanya berbicara dengan aplikasi Zotero di komputer yang sama (`127.0.0.1`), Read
Aloud memakai program suara di komputer yang sama, dan kanal kontrol serta server MCP hanya
berjalan bila Anda menjalankannya sendiri atau memakai AI Agent, dan hanya di komputer yang sama.
Pengelola repo ini tidak menerima data apa pun dari aplikasi.

**AI Agent** bersifat opsional dan memakai AI generatif. Fitur ini hanya bekerja bila Claude Code
terpasang dan Anda masuk dengan akun Claude atau memasukkan API key sendiri; datanya diproses
menurut [kebijakan privasi Anthropic](https://www.anthropic.com/legal/privacy). Agen boleh membaca
dokumen yang terbuka tanpa bertanya lagi, tetapi meminta izin sebelum mengubahnya. API key disimpan
di folder pengaturan Warkah tanpa enkripsi. Jawaban yang tidak pantas bisa dilaporkan lewat
**Report an Answer…** di panel AI Agent.

## Unduhan dan pemasangan

Semua berkasnya ada di
[rilis terbaru](https://github.com/andriyanto/warkah-release/releases/latest). `<ver>` adalah nomor versi,
dan `SHA256SUMS.txt` memuat checksum setiap berkas.

| Sistem | Berkas |
|---|---|
| Windows x64 | `warkah-<ver>-windows-x64.msi` (installer) atau `warkah-<ver>-windows-x64-portable.zip` |
| Windows ARM64 (Snapdragon) | `warkah-<ver>-windows-arm64.msi` atau `warkah-<ver>-windows-arm64-portable.zip` |
| macOS (Apple silicon dan Intel) | `warkah-<ver>-macos-universal.dmg`; baris perintah: `warkah-cli-<ver>-macos-universal.zip` |
| Linux x86_64 dan aarch64 | `warkah-<ver>-linux-<arch>.AppImage`, `.deb`, `.rpm`, atau `.tar.gz` |

Installer Windows memasang Warkah ke folder `Produktivitas\Warkah`:

| Jenis pemasangan | Folder |
|---|---|
| Hanya untuk saya (bawaan, tanpa hak administrator) | `%LOCALAPPDATA%\Programs\Produktivitas\Warkah` |
| Untuk semua pengguna | `C:\Program Files\Produktivitas\Warkah` |

Pemasang Warkah menggantikan WordKu yang terpasang, dan pengaturan WordKu ikut dibawa saat Warkah
pertama kali dijalankan. Pengaturan dan log Warkah ada di `%APPDATA%\Warkah` (Windows),
`~/Library/Application Support/Warkah` (macOS), atau `~/.config/warkah` (Linux).

Berkas rilis repo ini **belum ditandatangani (code signing)**, jadi Windows SmartScreen dan macOS
Gatekeeper akan memberi peringatan saat pertama dibuka. Periksa unduhan dengan `SHA256SUMS.txt`.
Aplikasi memberi tahu bila ada versi baru, tetapi tidak pernah memasangnya sendiri: Anda yang
mengunduh dan menjalankannya.

**Kalau aplikasi tidak terbuka di Windows:** coba renderer lain lewat PowerShell, dari folder
tempat `warkah.exe` berada:

```powershell
$env:WGPU_BACKEND = "vulkan"
& .\warkah.exe
Remove-Item Env:WGPU_BACKEND
```

## Membangun dari kode sumber

Perlu Rust versi terbaru (stable).

```sh
git clone https://github.com/andriyanto/warkah
cd warkah
cargo run --release -p warkah -- --sample        # aplikasi desktop dengan dokumen contoh
cargo run --release -p warkah -- laporan.docx    # membuka dokumen
```

Font bawaan, terjemahan antarmuka, serta data ejaan dan pemenggalan kata berasal dari
[warkah-support](https://github.com/andriyanto/warkah-support), pada commit yang tertulis di
`warkah-support.rev`. Tanpanya, antarmuka hanya berbahasa Inggris. Untuk menyertakannya:

```sh
git clone https://github.com/andriyanto/warkah-support ../warkah-support
git -C ../warkah-support checkout "$(cat warkah-support.rev)"
export CRAFT_I18N_DIR="$PWD/../warkah-support" CRAFT_FONTS_DIR="$PWD/../warkah-support"
cargo run --release -p warkah -- --sample
```

Paket dan pustaka di dalam kode bernama `warkah` dan `warkah-*`, variabel lingkungannya
`WARKAH_*`, dan program yang dihasilkan `warkah` dan `warkah-cli`. `cargo xtask ci` menjalankan
format, clippy, tes, pemeriksaan atribusi aset, dan pemeriksaan lapisan.

## Baris perintah dan agen AI

Semua tindakan di Warkah adalah perintah bernama, sehingga bisa dijalankan tanpa antarmuka grafis
lewat `warkah-cli`:

```sh
warkah-cli convert laporan.docx laporan.pdf      # docx, pdf, odt, rtf, html, md, tex, txt, png
warkah-cli text laporan.docx                     # teks polos
warkah-cli inspect laporan.docx                  # struktur dokumen dalam JSON
warkah-cli run --template sample \
  --cmd 'select.text={"text":"Membership"}' --cmd format.bold --save hasil.docx
```

`warkah-cli mcp` menjalankan server MCP untuk agen AI. Secara bawaan, agen hanya bisa membaca dan
menulis berkas di folder tempat server dimulai. Untuk mengendalikan aplikasi yang sedang berjalan,
mulai aplikasinya dengan `warkah --control 7981`, lalu jalankan
`warkah-cli mcp --connect 127.0.0.1:7981`. Rinciannya ada di [docs/mcp.md](docs/mcp.md) dan
[docs/control-protocol.md](docs/control-protocol.md).

## Unduhan dan dukungan resmi

Kode Warkah terbuka, jadi siapa pun bisa membuat salinan yang diubah. Yang resmi hanya ini:

- **Unduhan:** [rilis di andriyanto/warkah-release](https://github.com/andriyanto/warkah-release/releases)
  dan [Microsoft Store](https://apps.microsoft.com/detail/9PJCKBZF2HKK). Pemasang dari tempat
  lain bukan dari pengembang Warkah. Cocokkan berkas yang Anda unduh dengan `SHA256SUMS.txt` di
  halaman rilisnya:
  - Windows (PowerShell): `Get-FileHash .\warkah-<ver>-windows-x64.msi -Algorithm SHA256`
  - macOS: `shasum -a 256 warkah-<ver>-macos-universal.dmg`
  - Linux: `sha256sum -c SHA256SUMS.txt --ignore-missing`
- **Dukungan sukarela:** hanya lewat kode QRIS a.n. **DeveloperWarkah** yang tampil di
  **Help ▸ Dukungan**. Aplikasi pembayaran menampilkan nama penerima sebelum Anda membayar: bila
  namanya lain, batalkan.
- **Saran dan masukan:** WhatsApp `085110534589`.
- **Laporan dukungan:** [docs/laporan-dukungan.md](docs/laporan-dukungan.md).

Menemukan salinan Warkah yang meminta dukungan ke alamat lain? Laporkan lewat
[Issues](https://github.com/andriyanto/warkah/issues).

## Komunitas

Tombol **Join the community** di Warkah membuka bagian ini.

- **Grup WhatsApp:** [Gabung grup komunitas Warkah](https://chat.whatsapp.com/HjMTIq9OVu2BkFetBUpBFh)
  untuk tanya jawab santai dan kabar terbaru. Nomor HP Anda terlihat oleh anggota lain di grup,
  jadi bergabunglah hanya jika Anda nyaman dengan itu.
- **[GitHub Discussions](https://github.com/andriyanto/warkah/discussions):** untuk pertanyaan,
  ide, dan diskusi yang bisa dicari lagi nanti, tanpa membagikan nomor HP.

Laporan masalah sebaiknya tetap lewat [Issues](https://github.com/andriyanto/warkah/issues), supaya
tidak tenggelam di obrolan.

## Bantuan dan laporan masalah

Laporkan masalah atau usulkan perbaikan di
[Issues](https://github.com/andriyanto/warkah/issues). Sertakan versi Warkah (**Help › About
Warkah**), sistem operasi, langkah untuk mengulang masalahnya, dan berkas log `logs/warkah.log`
dari folder pengaturan di atas. Jangan melampirkan dokumen yang berisi data pribadi.

## Kebijakan code signing

**Status: berkas rilis repo ini belum ditandatangani.** Installer dan program Windows tidak
bertanda tangan, dan build macOS hanya bertanda tangan ad hoc tanpa notarisasi.

Proyek ini mengajukan code signing gratis untuk proyek sumber terbuka ke SignPath Foundation. Bila
diterima, kalimat berikut berlaku untuk build Windows, dan status di atas akan dihapus:

> Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by
> [SignPath Foundation](https://signpath.org).

Cara rilis dibuat, bertanda tangan atau tidak:

- Setiap perubahan masuk ke `main` lewat pull request. Banyak di antaranya disiapkan dengan agen
  AI (Claude), dan commit-nya menyebutkannya; pengelola meninjau dan menggabungkan masing-masing.
- Berkas rilis dibangun oleh GitHub Actions di repo
  [andriyanto/warkah-release](https://github.com/andriyanto/warkah-release) dari commit Warkah
  yang dipilih pengelola (workflow `release.yml` di sana), dan diterbitkan di repo itu. Tidak ada
  yang dibangun di komputer pribadi lalu diterbitkan.
- Rilis tetap berupa draf sampai pengelola memeriksa dan menerbitkannya.

Peran: committer, peninjau, dan penyetuju adalah [@andriyanto](https://github.com/andriyanto).

## Asal-usul dan lisensi

Warkah adalah versi modifikasi dari [WordCraft](https://github.com/storytold/wordcraft) dan
dikembangkan sebagai proyek tersendiri di repo ini. Warkah tidak dibuat, disponsori, atau
didukung oleh ArtCraft Team; nama dan logo ArtCraft adalah merek dagang mereka dan tidak dipakai
di sini. Perubahan teknis dibanding proyek asal dicatat di
[docs/technical-note-changes.md](docs/technical-note-changes.md).

Warkah adalah perangkat lunak bebas berlisensi
[GNU General Public License versi 3 atau yang lebih baru](LICENSE) (`GPL-3.0-or-later`): siapa
pun boleh memakai, mempelajari, mengubah, dan membagikannya, dengan syarat versi yang dibagikan
tetap berlisensi GPL dan kode sumbernya ikut tersedia. Warkah diberikan tanpa jaminan apa pun.

Sampai 24 Desember 2026 (versi 1.4.0 dan sebelumnya) Warkah berlisensi ganda MIT atau Apache 2.0;
salinan yang diterima dengan lisensi itu tetap memakainya. Bagian yang berasal dari WordCraft
diterbitkan pembuatnya dengan lisensi [MIT](LICENSE-MIT) atau [Apache 2.0](LICENSE-APACHE); kedua
teks lisensi dan pemberitahuan hak ciptanya tetap disertakan.

Hak cipta (c) 2026 ArtCraft Team dan para kontributor WordCraft; perubahan untuk Warkah: hak cipta
(c) 2026 andriyanto dan para kontributor Warkah. Pemberitahuan yang diwajibkan lisensi pihak
ketiga ada di [NOTICE](NOTICE), dan setiap aset beserta pembuat, sumber, dan lisensinya ada di
[ATTRIBUTION.md](ATTRIBUTION.md). Ikon Warkah dirancang oleh andriyanto; huruf pada ikon adalah
garis luar DejaVu Sans Condensed Bold (lisensi Bitstream Vera).
