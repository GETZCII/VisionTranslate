# VisionTranslate
# 📷 VisionTranslate

**VisionTranslate** is a desktop application that extracts text from images (OCR), translates it instantly from English to Turkish, and reads it aloud using smart text-to-speech technology.

![Python](https://img.shields.io/badge/Python-3.x-blue) ![GUI](https://img.shields.io/badge/GUI-Tkinter-green) ![OCR](https://img.shields.io/badge/OCR-Tesseract-orange)

---

## 🇬🇧 English Description

VisionTranslate is designed for gamers, students, and developers who need quick translation from images or screenshots. It captures the clipboard or a selected file, extracts the text, and provides an instant translation.

### 🌟 Key Features

* **📷 Advanced OCR:** Uses Google Tesseract to extract English text from images with high accuracy.
* **📋 Clipboard Support (Ctrl+V):** Just take a screenshot (Win+Shift+S) and press Ctrl+V in the app. No need to save files!
* **🗣️ Smart Text-to-Speech:** * Detects installed Windows voices automatically.
    * Reads original text in English (e.g., Zira, David).
    * Reads translated text in Turkish (detects "Tolga" or other TR voices).
* **⚡ Instant Translation:** Uses Google Translate infrastructure for fast results.
* **🖥️ User-Friendly GUI:** Simple and clean interface built with Tkinter.

### 🛠️ Installation & Requirements

1.  **Install Python Libraries:**
    ```bash
    pip install -r requirements.txt
    ```
    *(Libraries: `pytesseract`, `deep-translator`, `pyttsx3`, `Pillow`, `pyinstaller`)*

2.  **Install Tesseract-OCR (Mandatory):**
    * Download and install Tesseract-OCR.
    * **Path:** Must be installed at `C:\Program Files\Tesseract-OCR\tesseract.exe`.

### 🚀 Usage

1.  Run `VisionTranslate.py` (or the `.exe` file).
2.  Take a screenshot of any text.
3.  Press **Ctrl+V** in the app.
4.  Click the speaker icon 🔊 to listen to the pronunciation.

---

## 🇹🇷 Türkçe Açıklama

VisionTranslate, resimlerdeki veya ekran görüntülerindeki İngilizce metinleri okuyan (OCR), bunları saniyeler içinde Türkçeye çeviren ve her iki dilde sesli okuma yapabilen bir masaüstü aracıdır.

### 🌟 Temel Özellikler

* **📷 Gelişmiş OCR:** Resimlerdeki yazıları Tesseract altyapısı ile okur.
* **📋 Pano Desteği (Ctrl+V):** Ekran alıntısı (Win+Shift+S) aldıktan sonra uygulamaya gelip Ctrl+V yapmanız yeterlidir. Dosya kaydetmeye gerek yok!
* **🗣️ Akıllı Seslendirme:** * Bilgisayarınızdaki yüklü sesleri otomatik tarar.
    * İngilizce metni İngilizce aksanıyla okur.
    * Türkçe çeviriyi, sisteminizdeki Türkçe sesi (ör: Tolga) bularak okur.
* **⚡ Hızlı Çeviri:** Google Translate altyapısını kullanır.
* **🖥️ Kolay Arayüz:** Tkinter ile hazırlanmış sade ve anlaşılır tasarım.

### 🛠️ Kurulum ve Gereksinimler

1.  **Kütüphaneleri Yükleyin:**
    ```bash
    pip install -r requirements.txt
    ```
    *(Gerekli paketler: `pytesseract`, `deep-translator`, `pyttsx3`, `Pillow`, `pyinstaller`)*

2.  **Tesseract-OCR Kurulumu (Zorunlu):**
    * Tesseract-OCR programını indirip kurun.
    * **Konum:** Programın `C:\Program Files\Tesseract-OCR` klasöründe olması şarttır.

### 🚀 Nasıl Kullanılır?

1.  `VisionTranslate.py` dosyasını (veya `.exe` halini) çalıştırın.
2.  Çevirmek istediğiniz yerin ekran görüntüsünü alın.
3.  Uygulamaya gelip **Ctrl+V** yapın.
4.  Telaffuzu dinlemek için 🔊 butonlarını kullanın.

---

### 👨‍💻 Author / Yapımcı

Developed by **GETZCII(Muhammed Berat YILMAZ)**
