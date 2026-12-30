// Riwayat pengembangan Warkah
// ===========================
//
// Berkas ini hanya berisi komentar. Ia tidak didaftarkan sebagai modul, tidak dikompilasi,
// dan tidak mengubah apa pun pada aplikasi. Isinya ringkasan riwayat proyek, disusun dari
// catatan yang ada di repositori ini: docs/technical-note-changes.md (catatan teknis
// bernomor), NOTICE, docs/licensing.md, docs/releasing.md, dan riwayat git.
// Keadaan per 30 Desember 2026.
//
//
// 1. Asal-usul
// ------------
//
// Warkah adalah pengolah kata untuk Windows, macOS dan Linux, ditulis dengan bahasa Rust.
//
// Warkah bukan ditulis dari nol. Ia dikembangkan dari salinan proyek sumber terbuka
// WordCraft (github.com/storytold/wordcraft) pada commit 118eb8a tanggal 11 November 2026,
// saat WordCraft berversi 0.15.1. WordCraft diterbitkan oleh ArtCraft Team dan para
// kontributor WordCraft dengan lisensi MIT atau Apache-2.0.
//
// Sejak salinan itu, repositori ini dikembangkan sendiri oleh pemiliknya (akun GitHub
// andriyanto) dan tidak lagi mengikuti proyek asal. Perubahan proyek asal setelah
// 11 November 2026 tidak diambil. Warkah bukan rilis resmi ArtCraft dan tidak didukung
// oleh ArtCraft Team; nama dan logo ArtCraft tidak dipakai.
//
// Hak cipta, sebagaimana tertulis di NOTICE:
//   - bagian yang berasal dari WordCraft: (c) 2026 ArtCraft Team dan para kontributor
//     WordCraft;
//   - modifikasi untuk Warkah: (c) 2026 andriyanto dan para kontributor Warkah.
//
// Pekerjaan di repositori ini dilakukan pemiliknya bersama agen pemrograman AI (Claude).
// Commit dan pull request yang dibuat dengan agen itu mencantumkannya sebagai rekan
// penulis, sesuai aturan kerja di AGENTS.md.
//
//
// 2. Tiga nama
// ------------
//
//   - WordCraft: nama asal, dipakai sampai 20 November 2026 (rilis 1.0.0 sampai 1.0.2).
//   - WordKu:    20 November sampai 26 Desember 2026 (rilis 1.1.0 sampai 2.1.0).
//   - Warkah:    sejak 26 Desember 2026 (rilis 3.0.0 dan seterusnya).
//
// Pada penggantian nama terakhir, paket dan crate menjadi warkah dan warkah-*, program
// menjadi warkah dan warkah-cli, id aplikasi menjadi io.github.andriyanto.warkah, ikon
// diganti (surat terlipat membentuk huruf W), dan folder pengaturan WordKu dibawa serta.
// Dokumen yang ditulis WordKu tetap dapat dibaca.
//
//
// 3. Lisensi
// ----------
//
//   - Sampai 24 Desember 2026 (versi 1.4.0 dan sebelumnya): MIT atau Apache-2.0.
//   - Sejak 24 Desember 2026: GNU General Public License versi 3 atau yang lebih baru
//     (GPL-3.0-or-later), atas keputusan pemilik.
//
// Salinan versi lama tetap memakai lisensi lamanya. Bagian dari WordCraft dipakai di sini
// menurut Apache-2.0, yang dapat digabung dengan GPL versi 3; pemberitahuan hak cipta dan
// kedua teks lisensinya (LICENSE-MIT, LICENSE-APACHE) tetap disertakan.
//
//
// 4. Garis waktu
// --------------
//
// 11 sampai 13 November 2026: pekerjaan pertama
//   Keamanan dan ketahanan terhadap berkas yang rusak, penghematan memori model dokumen
//   dan tata letak, pembaca DOCX, biaya per ketikan, dan paginasi inkremental.
//   Rilis 1.0.0 dan 1.0.1 (13 November), 1.0.2 (18 November).
//
// 20 sampai 23 November 2026: WordKu
//   Nama baru WordKu. Pustaka waktu chrono diganti jiff setelah chrono dinyatakan tidak
//   dipelihara (RUSTSEC-2026-0543). Teks di layar didekatkan ke tampilan Windows.
//   Rilis 1.1.0 (21 November), 1.2.0 (22 November), 1.2.1 (23 November).
//
// 14 sampai 22 Desember 2026: fitur dokumen
//   Salin-tempel gambar dan bentuk antar-dokumen; cetak urutan terbalik dan kertas
//   campuran; header dan footer per bagian; Multilevel List pada judul.
//   Formula: blok rumus yang menghitung di dalam dokumen, dengan satuan, fungsi,
//   kalkulus, penyelesaian persamaan, dan panel Formula.
//   Canvas: blok gambar teknik di atas kertas milimeter.
//   Rilis 1.2.2 (17 Desember), 1.3.0 (21 Desember), 1.4.0 (22 Desember).
//
// 23 dan 24 Desember 2026: berdiri sendiri
//   Pustaka yang dulu diambil dari proyek asal (craft-libs, winprint, fork egui dan winit)
//   disimpan di repositori ini. CI ditulis sendiri. Rilis dipindah ke repositori
//   tersendiri. Font, data ejaan dan terjemahan dipusatkan di satu repositori pendukung.
//   Build web dihapus. Lisensi menjadi GPL-3.0-or-later.
//   Halaman sampul dari templat; konektor bentuk; Help > Video Tutorial; Help > Dukungan.
//   AI Agent: panel yang menjalankan Claude Code pada dokumen yang terbuka, dengan akun
//   pengguna sendiri.
//
// 25 dan 26 Desember 2026: versi 2
//   Ucapan menjadi teks di komputer pengguna (crate transcribe). Paket untuk Microsoft
//   Store. AI Agent: pencarian web atas izin pengguna, presentasi, satu agen per jendela.
//   Rilis 2.0.0 dan 2.0.1 (25 Desember), 2.1.0 (26 Desember, rilis terakhir bernama
//   WordKu).
//
// 26 dan 27 Desember 2026: Warkah
//   Nama baru Warkah di seluruh program, paket, ikon dan installer. Antarmuka berwarna
//   hijau sage. Halaman dukungan dengan kode QRIS dan komitmen pemilik.
//   Formula untuk lembar soal: nilai rumus di dalam teks, masukan dan pemeriksaan,
//   paket soal A, B, C, pilihan ganda, dan templat lembar soal di File > New.
//
// 28 dan 29 Desember 2026: versi 3.0.0
//   Format Painter dan Update to Match untuk semua jenis format. Dialog Modify Style dan
//   dialog Font baru, dengan menu samping dan pratinjau. Fitur OpenType, font tema,
//   Set As Default, dokumen baru memakai Arial. Setiap dialog milik jendelanya sendiri.
//   Change Cover. Dukungan hanya lewat QRIS.
//   Notulen: rekaman rapat ditulis menjadi teks dan disusun menjadi notulen, termasuk
//   Notulen Offline yang berjalan di komputer pengguna.
//   Rilis 3.0.0 (29 Desember), rilis pertama bernama Warkah.
//
// 30 Desember 2026: versi 3.0.1
//   Tema antarmuka: tema bawaan Muted Teal, tema buatan pengguna dengan berkas
//   .warkah-theme, dan Theme Editor dengan pratinjau langsung serta pemeriksaan
//   keterbacaan. Bahasa Indonesia menjadi bahasa antarmuka ke-29.
//   Versi dinaikkan ke 3.0.1; rilisnya dibangun dan diterbitkan dari repositori rilis.
//
//
// 5. Repositori
// -------------
//
//   - github.com/andriyanto/warkah           kode sumber (dulu andriyanto/wordcraft, lalu
//                                            andriyanto/wordku)
//   - github.com/andriyanto/warkah-support   font, data ejaan, terjemahan, templat
//   - github.com/andriyanto/warkah-release   rilis Warkah (3.0.0 dan seterusnya)
//   - github.com/andriyanto/wordku-release   rilis lama WordCraft dan WordKu (1.0.0
//                                            sampai 2.1.0)
//
//
// 6. Sumber dan batasnya
// ----------------------
//
// Rincian setiap perubahan, beserta alasan dan cara pengujiannya, ada di
// docs/technical-note-changes.md. Tanggal rilis 1.0.0 sampai 1.4.0 di atas adalah tanggal
// tag git; rilis berikutnya memakai tanggal terbit di halaman rilisnya. Ringkasan ini
// tidak menggantikan NOTICE dan docs/licensing.md: bila ada perbedaan, kedua berkas
// itulah yang berlaku.
