// Neptune Music - İlk açılış kurulum rehberi
// 4 adımlı merkez podyum deneyimi:
// 1. Ekran kartı (GPU) ve donanım hızlandırma seçimi (en çok VRAM'li kart önerilir)
// 2. Çevrimdışı yapay zekâ modeli (Whisper Base / Medium / Large v3)
// 3. Görsel sahne ve performans tercihi (Minimal / Dinamik / Stüdyo)
// 4. Akış ve indirme ses kalitesi (MP3 / Opus / FLAC)

(function () {
  'use strict';

  // SVG simgeleri (dış bağımlılık yok)
  const ICONS = {
    cpu: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="4" y="4" width="16" height="16" rx="2"/><rect x="9" y="9" width="6" height="6"/><path d="M9 1v3M15 1v3M9 20v3M15 20v3M20 9h3M20 14h3M1 9h3M1 14h3"/></svg>',
    rocket: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M4.5 16.5c-1.5 1.26-2 5-2 5s3.74-.5 5-2c.71-.84.7-2.13-.09-2.91a2.18 2.18 0 0 0-2.91-.09z"/><path d="m12 15-3-3a22 22 0 0 1 2-3.95A12.88 12.88 0 0 1 22 2c0 2.72-.78 7.5-6 11a22.35 22.35 0 0 1-4 2z"/><path d="M9 12H4s.55-3.03 2-4.5c1.23-1.23 3-1.5 3-1.5"/><path d="M15 15v5s3.03-.55 4.5-2c1.23-1.23 1.5-3 1.5-3"/></svg>',
    gpu: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="6" width="20" height="12" rx="2"/><path d="M6 12h.01M10 12h.01M14 12h.01M18 12h.01M6 2v4M10 2v4M14 2v4M18 2v4"/></svg>',
    balance: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="m3 12 7-2 7 2"/><path d="m20 10-3 9a2 2 0 0 1-2 1H9a2 2 0 0 1-2-1l-3-9"/><path d="M12 2v20"/></svg>',
    sparkle: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="m12 3-1.9 5.8a2 2 0 0 1-1.3 1.3L3 12l5.8 1.9a2 2 0 0 1 1.3 1.3L12 21l1.9-5.8a2 2 0 0 1 1.3-1.3L21 12l-5.8-1.9a2 2 0 0 1-1.3-1.3L12 3z"/></svg>',
    crown: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="m2 4 3 12h14l3-12-6 7-4-7-4 7-6-7zm3 16h14"/></svg>',
    shield: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/></svg>',
    stage: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/></svg>',
    flame: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M8.5 14.5A2.5 2.5 0 0 0 11 12c0-1.38-.5-2-1-3-1.072-2.143-.224-4.054 2-6 .5 2.5 2 4.9 4 6.5 2 1.6 3 3.5 3 5.5a7 7 0 1 1-14 0c0-1.153.433-2.294 1-3a2.5 2.5 0 0 0 2.5 2.5z"/></svg>',
    disk: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><circle cx="12" cy="12" r="3"/></svg>',
    headphones: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3 18v-6a9 9 0 0 1 18 0v6"/><path d="M21 19a2 2 0 0 1-2 2h-1a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2h3zM3 19a2 2 0 0 0 2 2h1a2 2 0 0 0 2-2v-3a2 2 0 0 0-2-2H3z"/></svg>',
    goldDisc: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><circle cx="12" cy="12" r="6"/><circle cx="12" cy="12" r="2"/></svg>',
    check: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><polyline points="20 6 9 17 4 12"/></svg>',
    arrowRight: '<svg viewBox="0 0 24 24" fill="currentColor"><path d="M10 6L8.59 7.41 13.17 12l-4.58 4.59L10 18l6-6z"/></svg>',
    arrowLeft: '<svg viewBox="0 0 24 24" fill="currentColor"><path d="M15.41 7.41L14 6l-6 6 6 6 1.41-1.41L10.83 12z"/></svg>'
  };

  // Sihirbaz metinleri. Uygulama dili değişince sihirbaz bir sonraki çizimde o dilde görünür.
  const TEXTS = {
    tr: {
      step1Badge: 'Adım 1 / 4 - Donanım Hızlandırma',
      step1Title: 'Yapay Zekâ İçin Ekran Kartı (GPU) Seçimi',
      step1Sub: 'Neptune, şarkı sözü transkripsiyonu ve çeviri özelliklerini kendi bilgisayarınızda çalıştırır. Kullanılacak ekran kartını seçin (en çok VRAM\'e sahip kart önceden önerildi).',
      step2Badge: 'Adım 2 / 4 - Yapay Zekâ Modeli',
      step2Title: 'Çevrimdışı Transkripsiyon Modeli',
      step2Sub: 'Yerel Whisper ses tanıma modelinin boyutunu seçin. Önerilen model hız ve doğruluk arasında en iyi dengeyi kurar.',
      preload: 'Önerilen modelleri hemen arka planda hazırla (ilk çalmada gecikme olmaz)',
      mediumSpecs: '1,5 GB bellek - Yüksek doğruluk',
      mediumDesc: 'Gürültülü konser ve canlı kayıtlarda enstrümanların arkasında kalan sözleri de yüksek doğrulukla yakalar. Orta ve üst seviye sistemler için uygundur.',
      baseRibbon: 'EN ÇOK TERCİH EDİLEN',
      baseSpecs: '~145 MB bellek - Çok hızlı - Dengeli doğruluk',
      baseDesc: 'Hız ve doğruluk arasında en iyi denge. Şarkı başlar başlamaz çevrimdışı transkripsiyon üretir; belleği ve işlemciyi neredeyse hiç yormaz.',
      largeSpecs: '3 GB+ bellek - En yüksek doğruluk - Çok dilli',
      largeDesc: 'En gelişmiş açık kaynaklı konuşma tanıma modeli. Nadir dillerde, arka vokallerde ve hızlı rap şarkılarında en hassas sonucu verir.',
      step3Badge: 'Adım 3 / 4 - Sahne ve Performans',
      step3Title: 'Görsel Sahne ve Performans Tercihi',
      step3Sub: 'Ritim Sahnesi animasyonlarının, dinamik ışıkların ve arayüz efektlerinin yoğunluğunu kullanım tarzınıza göre ayarlayın.',
      minimalTitle: 'Minimalist ve Oyun Modu',
      minimalSpecs: 'Sıfır GPU yükü - Sade müzik - Pil tasarrufu',
      minimalDesc: 'Tüm 3D sahne, spektrum ve ortam animasyonlarını kapatır. Dizüstü bilgisayarlarda pili korur, oyun oynarken arka planda yük oluşturmaz.',
      dynamicRibbon: 'VARSAYILAN DENEYİM',
      dynamicTitle: 'Akıllı Dinamik Sahne',
      dynamicSpecs: 'Senkron Ritim Sahnesi - Yumuşak renkler - 60 FPS',
      dynamicDesc: 'Müzikte davul veya gitar algılandığında sahnedeki enstrümanlar canlanır; albüm kapağına göre renk değiştiren ortam ışıkları parlar.',
      studioTitle: 'Tam Spektrum ve Stüdyo',
      studioSpecs: '10 bant DSP - 120 FPS spektrum - Parçacıklar',
      studioDesc: 'Tüm görsel efektleri, canlı ses dalgasını, dinamik arka plan videolarını ve yüksek yenileme hızlı analizörleri en yüksek kalitede çalıştırır.',
      step4Badge: 'Adım 4 / 4 - Akış ve İndirme',
      step4Title: 'Ses Akışı ve İndirme Kalitesi',
      step4Sub: 'Kütüphanenize eklenen veya indirilen şarkıların ses biçimini seçin.',
      mp3Title: 'Kompakt MP3 (192 kbps)',
      mp3Specs: 'Küçük dosya - Hızlı indirme',
      mp3Desc: 'Depolama alanınız veya internet kotanız sınırlıysa şarkıları az yer kaplayacak şekilde kaydeder.',
      opusRibbon: 'KRİSTAL NETLİK',
      opusTitle: 'Opus Yüksek Kalite (Önerilen)',
      opusSpecs: 'Yeni nesil codec - 256 kbps',
      opusDesc: 'Modern yayın standardı. MP3\'e göre yarı boyutta daha zengin tizler, derin baslar ve geniş dinamik aralık sunar.',
      flacTitle: 'FLAC Kayıpsız',
      flacSpecs: '24-bit / 48 kHz - Sıkıştırma kaybı yok',
      flacDesc: 'Kaynağı yeniden sıkıştırmadan, kayıpsız biçimde saklar; dosyalar büyüktür.',
      gpuRecRibbon: 'ÖNERİLEN (EN ÇOK VRAM)',
      gpuRecDesc: 'Sisteminizde en çok VRAM\'e ({vram}) sahip ekran kartı. Şarkı sözü transkripsiyonu ve çeviri modellerini en yüksek hızda çalıştırır.',
      gpuDesc: 'Sisteminizdeki grafik birimi ({vram}). Yapay zekâ hesaplamaları için DirectML donanım desteği sağlar.',
      fallbackGpuName: 'DirectML Donanım Hızlandırma (GPU)',
      fallbackGpuTitle: 'DirectML Ekran Kartı (GPU)',
      fallbackGpuDesc: 'Transkripsiyon, çeviri ve ses analizlerini ekran kartınızda DirectML ile çalıştırır. İşlemciye göre çok daha hızlıdır.',
      cpuName: 'İşlemci (CPU Modu)',
      cpuTitle: 'Yalnızca İşlemci (CPU Modu)',
      cpuSpecs: '0 MB VRAM - Düşük güç',
      cpuDesc: 'Tüm yapay zekâ hesaplamaları işlemcide yapılır. Ekran kartını hiç kullanmaz; oyun oynarken etkisi olmaz.',
      gpuOnlyBadge: 'Ekran Kartı Seçimi',
      gpuOnlySub: 'Yapay zekâ özelliklerinin çalışacağı ekran kartını seçin. En güçlü kart (en çok VRAM) önceden seçildi; modeller bu kartın belleğinde çalışır.',
      saveChoice: 'Seçimi Kaydet',
      finish: 'Kurulumu Tamamla ve Neptune\'e Başla',
      next: 'Devam Et',
      back: 'Geri',
      skip: 'Varsayılanlarla Hızlı Başla',
      selected: 'Seçildi',
      select: 'Seç',
      chosenCpu: 'İşlemci (CPU Modu) seçildi.',
      chosenGpu: '{name} seçildi.',
      toastGpuOnly: 'Yapay zekâ için {msg}',
      toastDone: 'Neptune kurulumu tamamlandı. {msg}'
    },
    en: {
      step1Badge: 'Step 1 / 4 - Hardware Acceleration',
      step1Title: 'Graphics Card (GPU) for AI',
      step1Sub: 'Neptune runs lyrics transcription and translation on your own computer. Choose the graphics card to use (the card with the most VRAM is recommended).',
      step2Badge: 'Step 2 / 4 - AI Model',
      step2Title: 'Offline Transcription Model',
      step2Sub: 'Choose the size of the local Whisper speech recognition model. The recommended model gives the best balance of speed and accuracy.',
      preload: 'Prepare the recommended models in the background now (no delay on first playback)',
      mediumSpecs: '1.5 GB memory - High accuracy',
      mediumDesc: 'Catches lyrics buried behind instruments, even in noisy concert and live recordings. Suited to mid- and high-end systems.',
      baseRibbon: 'MOST POPULAR',
      baseSpecs: '~145 MB memory - Very fast - Balanced accuracy',
      baseDesc: 'The best balance of speed and accuracy. Transcribes offline as soon as a song starts and barely touches memory or CPU.',
      largeSpecs: '3 GB+ memory - Highest accuracy - Multilingual',
      largeDesc: 'The most advanced open-source speech recognition model. Most precise on rare languages, backing vocals and fast rap.',
      step3Badge: 'Step 3 / 4 - Stage and Performance',
      step3Title: 'Visual Stage and Performance',
      step3Sub: 'Choose how intense the Rhythm Stage animations, dynamic lighting and interface effects should be.',
      minimalTitle: 'Minimal and Game Mode',
      minimalSpecs: 'Zero GPU load - Just music - Battery saving',
      minimalDesc: 'Turns off all 3D stage, spectrum and ambient animations. Saves laptop battery and stays out of the way while gaming.',
      dynamicRibbon: 'DEFAULT EXPERIENCE',
      dynamicTitle: 'Smart Dynamic Stage',
      dynamicSpecs: 'Synced Rhythm Stage - Soft colors - 60 FPS',
      dynamicDesc: 'Instruments on stage come alive when drums or guitar are detected, and ambient lights change color to match the album cover.',
      studioTitle: 'Full Spectrum and Studio',
      studioSpecs: '10-band DSP - 120 FPS spectrum - Particles',
      studioDesc: 'Runs every visual effect, the live waveform, dynamic background videos and high refresh rate analyzers at top quality.',
      step4Badge: 'Step 4 / 4 - Streaming and Downloads',
      step4Title: 'Streaming and Download Quality',
      step4Sub: 'Choose the audio format for songs added to or downloaded into your library.',
      mp3Title: 'Compact MP3 (192 kbps)',
      mp3Specs: 'Small files - Fast downloads',
      mp3Desc: 'Keeps songs small when storage or your data plan is limited.',
      opusRibbon: 'CRYSTAL CLEAR',
      opusTitle: 'Opus High Quality (Recommended)',
      opusSpecs: 'Next-gen codec - 256 kbps',
      opusDesc: 'The modern streaming standard. Richer highs, deeper bass and wider dynamic range than MP3 at half the size.',
      flacTitle: 'FLAC Lossless',
      flacSpecs: '24-bit / 48 kHz - No compression loss',
      flacDesc: 'Stores audio losslessly without re-compressing the source; files are large.',
      gpuRecRibbon: 'RECOMMENDED (MOST VRAM)',
      gpuRecDesc: 'The graphics card with the most VRAM ({vram}) in your system. Runs transcription and translation models at full speed.',
      gpuDesc: 'Graphics unit in your system ({vram}). Provides DirectML hardware support for AI work.',
      fallbackGpuName: 'DirectML Hardware Acceleration (GPU)',
      fallbackGpuTitle: 'DirectML Graphics Card (GPU)',
      fallbackGpuDesc: 'Runs transcription, translation and audio analysis on your graphics card with DirectML. Much faster than the CPU.',
      cpuName: 'Processor (CPU Mode)',
      cpuTitle: 'Processor Only (CPU Mode)',
      cpuSpecs: '0 MB VRAM - Low power',
      cpuDesc: 'All AI work runs on the processor. The graphics card is never used, so there is no impact while gaming.',
      gpuOnlyBadge: 'Graphics Card Selection',
      gpuOnlySub: 'Choose the graphics card for AI features. The most powerful card (most VRAM) is preselected; models run in its memory.',
      saveChoice: 'Save Choice',
      finish: 'Finish Setup and Start Neptune',
      next: 'Continue',
      back: 'Back',
      skip: 'Quick Start with Defaults',
      selected: 'Selected',
      select: 'Select',
      chosenCpu: 'Processor (CPU Mode) selected.',
      chosenGpu: '{name} selected.',
      toastGpuOnly: 'For AI: {msg}',
      toastDone: 'Neptune setup is complete. {msg}'
    },
    hu: {
      step1Badge: '1. lépés / 4 - Hardveres gyorsítás',
      step1Title: 'Videokártya (GPU) az MI-funkciókhoz',
      step1Sub: 'A Neptune a dalszöveg-átírást és a fordítást a saját gépeden futtatja. Válaszd ki a használandó videokártyát (a legtöbb VRAM-mal rendelkező kártya ajánlott).',
      step2Badge: '2. lépés / 4 - MI-modell',
      step2Title: 'Offline átírási modell',
      step2Sub: 'Válaszd ki a helyi Whisper beszédfelismerő modell méretét. Az ajánlott modell adja a legjobb egyensúlyt sebesség és pontosság között.',
      preload: 'Az ajánlott modellek előkészítése most a háttérben (az első lejátszás késés nélkül indul)',
      mediumSpecs: '1,5 GB memória - Nagy pontosság',
      mediumDesc: 'Zajos koncert- és élő felvételeken is felismeri a hangszerek mögé rejtett szöveget. Közép- és felsőkategóriás gépekhez ajánlott.',
      baseRibbon: 'A LEGNÉPSZERŰBB',
      baseSpecs: '~145 MB memória - Nagyon gyors - Kiegyensúlyozott pontosság',
      baseDesc: 'A legjobb egyensúly sebesség és pontosság között. A dal indulásakor azonnal offline átírást készít, és alig terheli a memóriát és a processzort.',
      largeSpecs: '3 GB+ memória - Legnagyobb pontosság - Többnyelvű',
      largeDesc: 'A legfejlettebb nyílt forráskódú beszédfelismerő modell. Ritka nyelveknél, háttérvokáloknál és gyors rapnél is a legpontosabb.',
      step3Badge: '3. lépés / 4 - Színpad és teljesítmény',
      step3Title: 'Vizuális színpad és teljesítmény',
      step3Sub: 'Állítsd be, mennyire legyenek intenzívek a Ritmusszínpad animációi, a dinamikus fények és a felületi effektek.',
      minimalTitle: 'Minimál és játék mód',
      minimalSpecs: 'Nulla GPU-terhelés - Csak zene - Akkukímélés',
      minimalDesc: 'Kikapcsolja az összes 3D színpad-, spektrum- és háttéranimációt. Kíméli a laptop akkumulátorát, és játék közben nem terheli a gépet.',
      dynamicRibbon: 'ALAPÉRTELMEZETT',
      dynamicTitle: 'Okos dinamikus színpad',
      dynamicSpecs: 'Szinkron Ritmusszínpad - Lágy színek - 60 FPS',
      dynamicDesc: 'Ha dob vagy gitár szól, a színpadon megelevenednek a hangszerek, a háttérfények pedig az albumborítóhoz igazodva váltanak színt.',
      studioTitle: 'Teljes spektrum és stúdió',
      studioSpecs: '10 sávos DSP - 120 FPS spektrum - Részecskék',
      studioDesc: 'Minden vizuális effektet, az élő hullámformát, a dinamikus háttérvideókat és a nagy frissítésű analizátorokat a legjobb minőségben futtatja.',
      step4Badge: '4. lépés / 4 - Lejátszás és letöltés',
      step4Title: 'Lejátszási és letöltési minőség',
      step4Sub: 'Válaszd ki a könyvtárba felvett vagy letöltött dalok hangformátumát.',
      mp3Title: 'Kompakt MP3 (192 kbps)',
      mp3Specs: 'Kis fájlok - Gyors letöltés',
      mp3Desc: 'Kevés helyet foglal, ha korlátozott a tárhely vagy az adatkeret.',
      opusRibbon: 'KRISTÁLYTISZTA',
      opusTitle: 'Opus kiváló minőség (ajánlott)',
      opusSpecs: 'Új generációs kodek - 256 kbps',
      opusDesc: 'A modern streaming szabvány. Fele akkora méretben gazdagabb magasakat, mélyebb basszust és szélesebb dinamikát ad, mint az MP3.',
      flacTitle: 'FLAC veszteségmentes',
      flacSpecs: '24 bit / 48 kHz - Nincs tömörítési veszteség',
      flacDesc: 'A forrást újratömörítés nélkül, veszteségmentesen tárolja; a fájlok nagyok.',
      gpuRecRibbon: 'AJÁNLOTT (LEGTÖBB VRAM)',
      gpuRecDesc: 'A rendszer legtöbb VRAM-mal ({vram}) rendelkező videokártyája. Teljes sebességgel futtatja az átírási és fordítási modelleket.',
      gpuDesc: 'A rendszer grafikus egysége ({vram}). DirectML hardveres támogatást nyújt az MI-feladatokhoz.',
      fallbackGpuName: 'DirectML hardveres gyorsítás (GPU)',
      fallbackGpuTitle: 'DirectML videokártya (GPU)',
      fallbackGpuDesc: 'Az átírást, a fordítást és a hangelemzést a videokártyán futtatja DirectML-lel. Sokkal gyorsabb a processzornál.',
      cpuName: 'Processzor (CPU mód)',
      cpuTitle: 'Csak processzor (CPU mód)',
      cpuSpecs: '0 MB VRAM - Alacsony fogyasztás',
      cpuDesc: 'Minden MI-számítás a processzoron fut. A videokártyát nem használja, így játék közben nincs hatása.',
      gpuOnlyBadge: 'Videokártya választása',
      gpuOnlySub: 'Válaszd ki, melyik videokártyán fussanak az MI-funkciók. A legerősebb kártya (legtöbb VRAM) előre ki van választva; a modellek ennek a memóriájában futnak.',
      saveChoice: 'Választás mentése',
      finish: 'Beállítás befejezése és indulás',
      next: 'Tovább',
      back: 'Vissza',
      skip: 'Gyors indítás alapbeállításokkal',
      selected: 'Kiválasztva',
      select: 'Kiválasztás',
      chosenCpu: 'Processzor (CPU mód) kiválasztva.',
      chosenGpu: '{name} kiválasztva.',
      toastGpuOnly: 'MI: {msg}',
      toastDone: 'A Neptune beállítása kész. {msg}'
    },
    ru: {
      step1Badge: 'Шаг 1 / 4 - Аппаратное ускорение',
      step1Title: 'Видеокарта (GPU) для ИИ',
      step1Sub: 'Neptune распознаёт и переводит тексты песен прямо на вашем компьютере. Выберите видеокарту (рекомендуется карта с наибольшим объёмом VRAM).',
      step2Badge: 'Шаг 2 / 4 - Модель ИИ',
      step2Title: 'Офлайн-модель распознавания',
      step2Sub: 'Выберите размер локальной модели распознавания речи Whisper. Рекомендуемая модель даёт лучший баланс скорости и точности.',
      preload: 'Подготовить рекомендуемые модели в фоне сейчас (первое воспроизведение без задержки)',
      mediumSpecs: '1,5 ГБ памяти - Высокая точность',
      mediumDesc: 'Распознаёт слова даже за инструментами, в шумных концертных и живых записях. Подходит для систем среднего и высокого уровня.',
      baseRibbon: 'САМЫЙ ПОПУЛЯРНЫЙ',
      baseSpecs: '~145 МБ памяти - Очень быстро - Сбалансированная точность',
      baseDesc: 'Лучший баланс скорости и точности. Распознаёт текст офлайн сразу после начала песни и почти не нагружает память и процессор.',
      largeSpecs: '3 ГБ+ памяти - Максимальная точность - Многоязычная',
      largeDesc: 'Самая продвинутая открытая модель распознавания речи. Точнее всего на редких языках, бэк-вокале и быстром рэпе.',
      step3Badge: 'Шаг 3 / 4 - Сцена и производительность',
      step3Title: 'Визуальная сцена и производительность',
      step3Sub: 'Настройте интенсивность анимаций Ритм-сцены, динамического освещения и эффектов интерфейса.',
      minimalTitle: 'Минимальный и игровой режим',
      minimalSpecs: 'Без нагрузки на GPU - Только музыка - Экономия батареи',
      minimalDesc: 'Отключает все 3D-анимации сцены, спектра и фона. Бережёт батарею ноутбука и не мешает в играх.',
      dynamicRibbon: 'ПО УМОЛЧАНИЮ',
      dynamicTitle: 'Умная динамическая сцена',
      dynamicSpecs: 'Синхронная Ритм-сцена - Мягкие цвета - 60 FPS',
      dynamicDesc: 'Когда звучат барабаны или гитара, инструменты на сцене оживают, а фоновый свет меняет цвет под обложку альбома.',
      studioTitle: 'Полный спектр и студия',
      studioSpecs: '10-полосный DSP - Спектр 120 FPS - Частицы',
      studioDesc: 'Запускает все визуальные эффекты, живую волну, динамические фоновые видео и анализаторы с высокой частотой обновления в максимальном качестве.',
      step4Badge: 'Шаг 4 / 4 - Воспроизведение и загрузка',
      step4Title: 'Качество воспроизведения и загрузки',
      step4Sub: 'Выберите аудиоформат для песен, добавляемых или загружаемых в библиотеку.',
      mp3Title: 'Компактный MP3 (192 кбит/с)',
      mp3Specs: 'Маленькие файлы - Быстрая загрузка',
      mp3Desc: 'Экономит место, если хранилище или трафик ограничены.',
      opusRibbon: 'КРИСТАЛЬНАЯ ЧИСТОТА',
      opusTitle: 'Opus высокого качества (рекомендуется)',
      opusSpecs: 'Кодек нового поколения - 256 кбит/с',
      opusDesc: 'Современный стандарт стриминга. Более богатые верха, глубокий бас и широкий динамический диапазон при вдвое меньшем размере, чем MP3.',
      flacTitle: 'FLAC без потерь',
      flacSpecs: '24 бит / 48 кГц - Без потерь при сжатии',
      flacDesc: 'Сохраняет звук без потерь, не пережимая источник; файлы большие.',
      gpuRecRibbon: 'РЕКОМЕНДУЕТСЯ (БОЛЬШЕ ВСЕГО VRAM)',
      gpuRecDesc: 'Видеокарта с наибольшим объёмом VRAM ({vram}) в системе. Запускает модели распознавания и перевода на полной скорости.',
      gpuDesc: 'Графический адаптер в системе ({vram}). Обеспечивает аппаратную поддержку DirectML для задач ИИ.',
      fallbackGpuName: 'Аппаратное ускорение DirectML (GPU)',
      fallbackGpuTitle: 'Видеокарта DirectML (GPU)',
      fallbackGpuDesc: 'Выполняет распознавание, перевод и анализ звука на видеокарте через DirectML. Намного быстрее процессора.',
      cpuName: 'Процессор (режим CPU)',
      cpuTitle: 'Только процессор (режим CPU)',
      cpuSpecs: '0 МБ VRAM - Низкое энергопотребление',
      cpuDesc: 'Все вычисления ИИ выполняются на процессоре. Видеокарта не используется, поэтому в играх влияния нет.',
      gpuOnlyBadge: 'Выбор видеокарты',
      gpuOnlySub: 'Выберите видеокарту для функций ИИ. Самая мощная карта (больше всего VRAM) выбрана заранее; модели работают в её памяти.',
      saveChoice: 'Сохранить выбор',
      finish: 'Завершить настройку и начать',
      next: 'Далее',
      back: 'Назад',
      skip: 'Быстрый старт с настройками по умолчанию',
      selected: 'Выбрано',
      select: 'Выбрать',
      chosenCpu: 'Выбран процессор (режим CPU).',
      chosenGpu: 'Выбрано: {name}.',
      toastGpuOnly: 'Для ИИ: {msg}',
      toastDone: 'Настройка Neptune завершена. {msg}'
    }
  };

  function L(key, vars) {
    const lang = (typeof window.__neptuneGetLang === 'function' && window.__neptuneGetLang()) || 'tr';
    let text = (TEXTS[lang] || TEXTS.en)[key] ?? TEXTS.tr[key] ?? key;
    if (vars) for (const [k, v] of Object.entries(vars)) text = text.split(`{${k}}`).join(v);
    return text;
  }

  // Metinleri HTML'e koymadan önce kaçırır (ekran kartı adı sistemden gelir).
  const esc = (value) => String(value ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));

  // Kart ve adım metinleri işlev olarak tutulur; böylece her çizimde geçerli dilde okunur.
  const t = (key, vars) => () => L(key, vars);
  const val = (v) => (typeof v === 'function' ? v() : v);
  // Düğme simgeleri boyutsuz SVG olduğundan düğmenin tamamını kaplıyordu; 16 piksele sabitlenir.
  const btnIcon = (svg) => svg.replace('<svg ', '<svg width="16" height="16" ');

  // 4 adımlı kurulum veri modeli (ilk adım algılanan ekran kartlarıyla doldurulur)
  const WIZARD_STEPS = [
    {
      id: 'ai-hardware',
      badge: t('step1Badge'),
      title: t('step1Title'),
      subtitle: t('step1Sub'),
      settingKey: 'aiHardware',
      defaultValue: 'gpu-default',
      cards: []
    },
    {
      id: 'ai-models',
      badge: t('step2Badge'),
      title: t('step2Title'),
      subtitle: t('step2Sub'),
      settingKey: 'whisperModel',
      defaultValue: 'base',
      extraOption: {
        id: 'preloadModels',
        label: t('preload'),
        defaultChecked: true
      },
      cards: [
        { id: 'medium', icon: ICONS.balance, title: 'Whisper Medium', specs: t('mediumSpecs'), desc: t('mediumDesc'), isRecommended: false },
        { id: 'base', icon: ICONS.sparkle, ribbon: t('baseRibbon'), title: 'Whisper Base', specs: t('baseSpecs'), desc: t('baseDesc'), isRecommended: true },
        { id: 'large', icon: ICONS.crown, title: 'Whisper Large v3', specs: t('largeSpecs'), desc: t('largeDesc'), isRecommended: false }
      ]
    },
    {
      id: 'stage-performance',
      badge: t('step3Badge'),
      title: t('step3Title'),
      subtitle: t('step3Sub'),
      settingKey: 'performanceMode',
      defaultValue: 'dynamic',
      cards: [
        { id: 'minimal', icon: ICONS.shield, title: t('minimalTitle'), specs: t('minimalSpecs'), desc: t('minimalDesc'), isRecommended: false },
        { id: 'dynamic', icon: ICONS.stage, ribbon: t('dynamicRibbon'), title: t('dynamicTitle'), specs: t('dynamicSpecs'), desc: t('dynamicDesc'), isRecommended: true },
        { id: 'studio', icon: ICONS.flame, title: t('studioTitle'), specs: t('studioSpecs'), desc: t('studioDesc'), isRecommended: false }
      ]
    },
    {
      id: 'audio-quality',
      badge: t('step4Badge'),
      title: t('step4Title'),
      subtitle: t('step4Sub'),
      settingKey: 'audioFormat',
      defaultValue: 'opus',
      cards: [
        { id: 'mp3', icon: ICONS.disk, title: t('mp3Title'), specs: t('mp3Specs'), desc: t('mp3Desc'), isRecommended: false },
        { id: 'opus', icon: ICONS.headphones, ribbon: t('opusRibbon'), title: t('opusTitle'), specs: t('opusSpecs'), desc: t('opusDesc'), isRecommended: true },
        { id: 'flac', icon: ICONS.goldDisc, title: t('flacTitle'), specs: t('flacSpecs'), desc: t('flacDesc'), isRecommended: false }
      ]
    }
  ];

  // Etkin sihirbaz durumu
  let currentStep = 0;
  const userSelections = {
    aiHardware: 'gpu-default',
    aiGpuDeviceId: 0,
    aiGpuName: '',
    whisperModel: 'base',
    preloadModels: true,
    performanceMode: 'dynamic',
    audioFormat: 'opus'
  };

  let detectedGpusList = [];

  // DOM öğeleri
  let overlayEl = null;
  let titleEl = null;
  let subtitleEl = null;
  let badgeLabelEl = null;
  let stepsIndicatorEl = null;
  let podiumEl = null;
  let extraOptionWrapEl = null;
  let extraCheckEl = null;
  let extraLabelEl = null;
  let prevBtn = null;
  let nextBtn = null;
  let skipBtn = null;

  // Kurulum tamamlanmış ama ekran kartı seçilmemişse yalnızca kart adımı gösterilir;
  // bu durumda diğer ayarlar (model, ses biçimi, performans) değiştirilmez.
  let gpuOnly = false;
  const activeStepCount = () => (gpuOnly ? 1 : WIZARD_STEPS.length);
  const WHISPER_TO_AI_MODEL = { base: 'base', medium: 'large-v3-turbo', large: 'large-v3' };

  async function populateHardwareCards() {
    try {
      if (window.neptune && typeof window.neptune.listGpus === 'function') {
        const gpus = await window.neptune.listGpus();
        if (Array.isArray(gpus) && gpus.length > 0) {
          // CPU seçeneği aşağıda ayrıca eklenir; listedeki CPU girdisi tekrar gösterilmez.
          detectedGpusList = gpus.filter((gpu) => !gpu.isCpu);
        }
      }
    } catch (err) {
      console.warn('[OnboardingWizard] GPU listesi alınamadı:', err);
    }

    const cards = [];
    let recCardId = null;

    if (detectedGpusList.length > 0) {
      detectedGpusList.forEach((gpu) => {
        const isRec = Boolean(gpu.isRecommended);
        const cardId = `gpu-${gpu.deviceId}`;
        const vramText = gpu.vramMB >= 1024
          ? `${(gpu.vramMB / 1024).toFixed(1)} GB VRAM`
          : `${gpu.vramMB} MB VRAM`;

        if (isRec && !recCardId) {
          recCardId = cardId;
          userSelections.aiHardware = cardId;
          userSelections.aiGpuDeviceId = gpu.deviceId;
          userSelections.aiGpuName = gpu.name;
        }

        cards.push({
          id: cardId,
          deviceId: gpu.deviceId,
          gpuName: gpu.name,
          icon: ICONS.gpu,
          ribbon: isRec ? t('gpuRecRibbon') : null,
          title: gpu.name,
          specs: `${vramText} - DirectX 12 DirectML`,
          desc: isRec ? t('gpuRecDesc', { vram: vramText }) : t('gpuDesc', { vram: vramText }),
          isRecommended: isRec
        });
      });
    } else {
      // Ekran kartı listesi alınamazsa varsayılan DirectML kartı
      cards.push({
        id: 'gpu-0',
        deviceId: 0,
        gpuName: L('fallbackGpuName'),
        icon: ICONS.rocket,
        ribbon: t('gpuRecRibbon'),
        title: t('fallbackGpuTitle'),
        specs: 'NVIDIA / AMD / Intel - DirectX 12',
        desc: t('fallbackGpuDesc'),
        isRecommended: true
      });
      recCardId = 'gpu-0';
      userSelections.aiHardware = 'gpu-0';
      userSelections.aiGpuDeviceId = 0;
      userSelections.aiGpuName = 'DirectML GPU';
    }

    // İşlemci (CPU modu) seçeneği
    cards.push({
      id: 'cpu',
      deviceId: -1,
      gpuName: L('cpuName'),
      icon: ICONS.cpu,
      title: t('cpuTitle'),
      specs: t('cpuSpecs'),
      desc: t('cpuDesc'),
      isRecommended: false
    });

    WIZARD_STEPS[0].cards = cards;
    if (recCardId) {
      WIZARD_STEPS[0].defaultValue = recCardId;
    }
  }

  function initElements() {
    overlayEl = document.getElementById('neptune-onboarding-wizard');
    if (!overlayEl) return false;

    titleEl = document.getElementById('wizard-title');
    subtitleEl = document.getElementById('wizard-subtitle');
    badgeLabelEl = document.getElementById('wizard-step-label');
    stepsIndicatorEl = document.getElementById('wizard-steps-indicator');
    podiumEl = document.getElementById('wizard-podium');
    extraOptionWrapEl = document.getElementById('wizard-extra-option-wrap');
    extraCheckEl = document.getElementById('wizard-extra-preload-check');
    extraLabelEl = document.getElementById('wizard-extra-preload-label');
    prevBtn = document.getElementById('wizard-prev-btn');
    nextBtn = document.getElementById('wizard-next-btn');
    skipBtn = document.getElementById('wizard-skip-btn');

    bindGlobalEvents();
    return true;
  }

  let eventsBound = false;
  function bindGlobalEvents() {
    // initElements birden çok kez çağrılabilir; dinleyiciler tek kez bağlanır.
    if (eventsBound) return;
    eventsBound = true;

    if (prevBtn) {
      prevBtn.addEventListener('click', () => {
        if (currentStep > 0) {
          goToStep(currentStep - 1);
        }
      });
    }

    if (nextBtn) {
      nextBtn.addEventListener('click', () => {
        if (currentStep < activeStepCount() - 1) {
          goToStep(currentStep + 1);
        } else {
          finishWizard();
        }
      });
    }

    if (skipBtn) {
      skipBtn.addEventListener('click', () => {
        // En çok VRAM'li önerilen ekran kartıyla hızlı tamamla
        const recCard = WIZARD_STEPS[0].cards.find(c => c.isRecommended) || WIZARD_STEPS[0].cards[0];
        if (recCard) {
          userSelections.aiHardware = recCard.id;
          userSelections.aiGpuDeviceId = recCard.deviceId;
          userSelections.aiGpuName = recCard.gpuName;
        }
        userSelections.whisperModel = 'base';
        userSelections.preloadModels = true;
        userSelections.performanceMode = 'dynamic';
        userSelections.audioFormat = 'opus';
        finishWizard();
      });
    }

    if (extraCheckEl) {
      extraCheckEl.addEventListener('change', (e) => {
        userSelections.preloadModels = e.target.checked;
      });
    }

    // Ayarlardaki "Kurulum Rehberini Tekrar Aç" düğmesi
    const reopenBtn = document.getElementById('btn-reopen-onboarding-wizard');
    if (reopenBtn) {
      reopenBtn.addEventListener('click', () => {
        window.__neptuneOpenWizard(true);
      });
    }

    // Sihirbaz açıkken dil değişirse metinler hemen yenilenir.
    window.addEventListener('neptune:language-changed', () => {
      if (overlayEl && !overlayEl.hidden) renderStep(currentStep);
    });
  }

  function renderStep(index) {
    const stepData = WIZARD_STEPS[index];
    if (!stepData) return;

    // Başlıklar ve rozet
    if (badgeLabelEl) badgeLabelEl.textContent = gpuOnly ? L('gpuOnlyBadge') : val(stepData.badge);
    if (titleEl) titleEl.textContent = val(stepData.title);
    if (subtitleEl) {
      subtitleEl.textContent = gpuOnly ? L('gpuOnlySub') : val(stepData.subtitle);
    }

    // Nokta göstergeleri
    if (stepsIndicatorEl) stepsIndicatorEl.style.display = gpuOnly ? 'none' : '';
    if (stepsIndicatorEl) {
      const dots = stepsIndicatorEl.querySelectorAll('.wizard-step-dot');
      dots.forEach((dot, dotIdx) => {
        dot.classList.toggle('is-active', dotIdx === index);
        dot.classList.toggle('is-completed', dotIdx < index);
      });
    }

    // Ek seçenek (model ön indirme)
    if (extraOptionWrapEl) {
      if (stepData.extraOption) {
        extraOptionWrapEl.style.display = 'inline-flex';
        if (extraLabelEl) extraLabelEl.textContent = val(stepData.extraOption.label);
        if (extraCheckEl) extraCheckEl.checked = userSelections.preloadModels;
      } else {
        extraOptionWrapEl.style.display = 'none';
      }
    }

    // Düğme metinleri ve durumları
    if (prevBtn) {
      prevBtn.disabled = index === 0;
      prevBtn.innerHTML = `${btnIcon(ICONS.arrowLeft)} ${esc(L('back'))}`;
    }
    if (skipBtn) {
      skipBtn.textContent = L('skip');
    }

    if (nextBtn) {
      if (gpuOnly) {
        nextBtn.innerHTML = `${esc(L('saveChoice'))} ${btnIcon(ICONS.check)}`;
      } else if (index === WIZARD_STEPS.length - 1) {
        nextBtn.innerHTML = `${esc(L('finish'))} ${btnIcon(ICONS.check)}`;
      } else {
        nextBtn.innerHTML = `${esc(L('next'))} ${btnIcon(ICONS.arrowRight)}`;
      }
    }

    // Podyum kartları
    if (podiumEl) {
      podiumEl.innerHTML = '';
      const currentSelectedVal = userSelections[stepData.settingKey] || stepData.defaultValue;

      stepData.cards.forEach((card) => {
        const cardEl = document.createElement('div');
        const isRec = card.isRecommended;
        const isSelected = card.id === currentSelectedVal;

        cardEl.className = 'wizard-card' +
          (isRec ? ' is-recommended' : '') +
          (isSelected ? ' is-selected' : '');
        cardEl.dataset.cardId = card.id;

        let ribbonHtml = '';
        if (isRec && card.ribbon) {
          ribbonHtml = `<div class="wizard-recommended-ribbon">${esc(val(card.ribbon))}</div>`;
        }

        cardEl.innerHTML = `
          ${ribbonHtml}
          <div class="wizard-card-icon-wrap">
            ${card.icon}
          </div>
          <h3 class="wizard-card-title">${esc(val(card.title))}</h3>
          <div class="wizard-card-specs">${esc(val(card.specs))}</div>
          <p class="wizard-card-desc">${esc(val(card.desc))}</p>
          <div class="wizard-card-radio">
            <span class="wizard-radio-circle"></span>
            <span>${esc(isSelected ? L('selected') : L('select'))}</span>
          </div>
        `;

        cardEl.addEventListener('click', () => {
          userSelections[stepData.settingKey] = card.id;

          if (stepData.id === 'ai-hardware') {
            userSelections.aiGpuDeviceId = card.deviceId;
            userSelections.aiGpuName = card.gpuName;
          }

          // Podyumdaki diğer kartların seçimini kaldır
          podiumEl.querySelectorAll('.wizard-card').forEach((c) => {
            c.classList.remove('is-selected');
            const radioSpan = c.querySelector('.wizard-card-radio span:last-child');
            if (radioSpan) radioSpan.textContent = L('select');
          });
          cardEl.classList.add('is-selected');
          const myRadioSpan = cardEl.querySelector('.wizard-card-radio span:last-child');
          if (myRadioSpan) myRadioSpan.textContent = L('selected');
        });

        podiumEl.appendChild(cardEl);
      });
    }
  }

  function goToStep(newIndex) {
    if (!podiumEl) return;
    currentStep = newIndex;
    podiumEl.style.opacity = '0';
    podiumEl.style.transform = 'translateY(8px)';
    podiumEl.style.transition = 'all 0.22s ease';

    setTimeout(() => {
      renderStep(currentStep);
      podiumEl.style.opacity = '1';
      podiumEl.style.transform = 'translateY(0)';
    }, 220);
  }

  async function finishWizard() {
    if (!overlayEl) return;

    const isCpuMode = userSelections.aiHardware === 'cpu' || userSelections.aiGpuDeviceId === -1;

    // Ekran kartı seçimini kaydet
    try {
      if (window.neptune && typeof window.neptune.setGpuChoice === 'function') {
        await window.neptune.setGpuChoice({
          deviceId: isCpuMode ? -1 : (userSelections.aiGpuDeviceId ?? 0),
          name: isCpuMode ? 'CPU Modu' : (userSelections.aiGpuName || 'DirectML GPU')
        });
      }
    } catch (gpuErr) {
      console.warn('[OnboardingWizard] GPU tercihi kaydedilemedi:', gpuErr);
    }

    const chosenGpuMsg = isCpuMode
      ? L('chosenCpu')
      : L('chosenGpu', { name: userSelections.aiGpuName || 'GPU' });

    if (gpuOnly) {
      closeWizardOverlay();
      if (typeof window.showToast === 'function') {
        window.showToast(L('toastGpuOnly', { msg: chosenGpuMsg }));
      }
      return;
    }

    // Ayarları derle
    const whisperModel = userSelections.whisperModel || 'base';
    const payload = {
      setupWizardCompleted: true,
      aiGpuChosen: true,
      aiGpuDeviceId: isCpuMode ? -1 : (userSelections.aiGpuDeviceId ?? 0),
      aiGpuName: isCpuMode ? 'CPU Modu' : (userSelections.aiGpuName || 'DirectML GPU'),
      aiDevice: isCpuMode ? 'cpu' : 'gpu',
      whisperModel,
      // Uygulama Whisper boyutunu aiModel ayarından okur.
      aiModel: WHISPER_TO_AI_MODEL[whisperModel] || 'base',
      aiModelChosen: true,
      downloadAudioFormat: userSelections.audioFormat || 'opus'
    };

    if (userSelections.performanceMode === 'minimal') {
      payload.gpuSaver = true;
      payload.beatStageEnabled = false;
      payload.ambientAnimations = false;
    } else if (userSelections.performanceMode === 'dynamic') {
      payload.gpuSaver = false;
      payload.beatStageEnabled = true;
      payload.ambientAnimations = true;
    } else if (userSelections.performanceMode === 'studio') {
      payload.gpuSaver = false;
      payload.beatStageEnabled = true;
      payload.ambientAnimations = true;
      payload.trackVideoAutoDownload = true;
    }

    try {
      if (window.neptune && typeof window.neptune.setSettings === 'function') {
        await window.neptune.setSettings(payload);
      }
    } catch (err) {
      console.warn('[OnboardingWizard] Ayarlar kaydedilemedi:', err);
    }

    // Model ön indirme
    if (userSelections.preloadModels && window.neptune) {
      // Eskiden köprüde olmayan bir işlevi çağırdığı için seçenek hiçbir şey yapmıyordu. Ayarlardaki
      // "modeli indir" düğmesiyle aynı yol: Whisper arka planda indirilir, ilerleme bildirimle gösterilir.
      if (typeof window.neptune.preloadAiModels === 'function') {
        window.neptune.preloadAiModels(['whisper'], payload.aiModel).catch((e) => {
          console.warn('[OnboardingWizard] Model ön yükleme uyarısı:', e?.message || e);
        });
      }
    }

    closeWizardOverlay();

    // Hoş geldin bildirimi
    if (typeof window.showToast === 'function') {
      window.showToast(L('toastDone', { msg: chosenGpuMsg }));
    }
  }

  function closeWizardOverlay() {
    overlayEl.classList.remove('is-active');
    setTimeout(() => {
      overlayEl.hidden = true;
    }, 400);
  }

  async function openWizard(force = false, onlyGpu = false) {
    if (!overlayEl) {
      initElements();
    }
    if (!overlayEl) return;
    gpuOnly = Boolean(onlyGpu);

    await populateHardwareCards();

    currentStep = 0;
    renderStep(0);

    overlayEl.hidden = false;
    // Zorunlu yeniden akışla CSS animasyonunu tetikle
    void overlayEl.offsetWidth;
    overlayEl.classList.add('is-active');
  }

  // Pencereye işlevi kaydet
  window.__neptuneOpenWizard = openWizard;

  // İlk açılış kontrolü: ekran kartı seçilmediyse veya sihirbaz tamamlanmadıysa aç
  async function checkFirstLaunch() {
    if (!initElements()) return;

    try {
      if (window.neptune && typeof window.neptune.getSettings === 'function') {
        const settings = await window.neptune.getSettings();
        let gpuChoice = null;
        if (typeof window.neptune.getGpuChoice === 'function') {
          gpuChoice = await window.neptune.getGpuChoice();
        }

        // İlk açılışta veya ekran kartı seçimi henüz yapılmadıysa sihirbazı otomatik aç
        const needsGpuSelection = !settings?.aiGpuChosen || !gpuChoice?.chosen;
        const needsWizard = settings?.setupWizardCompleted === false;

        if (needsWizard) {
          setTimeout(() => {
            openWizard(false);
          }, 800);
        } else if (needsGpuSelection) {
          setTimeout(() => {
            openWizard(false, true);
          }, 800);
        }
      }
    } catch (err) {
      console.warn('[OnboardingWizard] Başlangıç kontrolü başarısız:', err);
    }
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', checkFirstLaunch);
  } else {
    setTimeout(checkFirstLaunch, 300);
  }
})();
