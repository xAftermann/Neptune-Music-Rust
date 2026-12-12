(function () {
  'use strict';

  const NEPTUNE_QUOTES = [
    "Kimse ziyaret etmesede Neptune dönmeye devam eder (milyarlarca yıl olduğu gibi)",
    "Belkide dönmeyi Neptune seçmemiştir",
    "Neptune'nin çok fazla elması vardır fakat değerlendirecek bir imkanı yoktur.",
    "Neptune'nin tek misafiri 1989'da geldi. Çay bile içmeden gitti.",
    "Voyager 2, Neptune'nin yaklaşık beş bin kilometre yakınından geçti. Dokunamayacak kadar yakın, kalamayacak kadar hızlıydı.",
    "Neptune'ye on iki yılda ulaşıldı, birkaç saatte geçildi. Ziyaret etmekle yanından geçmek aynı şey değil.",
    "Voyager 2, Neptune'ye bir kez baktı ve yoluna devam etti. Çoğu insan gibi.",
    "1989'dan beri Neptune'nin kapısını çalan olmadı.",
    "Neptune'nin ziyaretçi defterinde tek imza var: Voyager 2.",
    "Neptune'yi tek bir uçuşla gördük. Yine de onu tanıdığımızı sanıyoruz.",
    "Neptune'ye gönderdiğin bir mesaj dört saatte ulaşır, cevabı almak için sekiz saat beklersin. Uzak ilişkiler böyledir.",
    "Neptune'yi yalnız yapan şey uzaklığı değil, uğrayanın olmamasıdır.",
    "Dünya, Neptune'yi 1989'da bir kez yakından gördü. Sonra yine uzaktan sevmeye devam etti.",
    "Neptune'ye neden döndüğünü soran olmadı. Cevabı da yok zaten.",
    "Dönmek Neptune için bir karar değil, bir miras.",
    "Neptune'yi dönmeye başlatan şey milyarlarca yıl önce bitti. O hâlâ dönüyor.",
    "Dönerken alkışlayan olmadı, dursa kınayan olmazdı. Neptune yine de döner.",
    "Neptune kimseye bir şey kanıtlamaya çalışmıyor. Sadece dönüyor.",
    "Neptune yine on altı saatlik bir günü bitirdi (kimse kutlamadı).",
    "Neptune'nin bir günü kaç saat sürer? Bunu kesin olarak ancak 1989'da öğrendik. Milyarlarca yıl döndü, kimse sayamadı.",
    "Neptune yaklaşık 28 derece eğik duruyor. Eğik durmak devrilmek değildir.",
    "Yörünge, sürekli düşüp hiç çarpmamaktır. Neptune bunu dört buçuk milyar yıldır yapıyor.",
    "Neptune her turda neredeyse aynı mesafeden döner. Ne yaklaşır ne uzaklaşır. Buna sadakat de diyebilirsin, çaresizlik de.",
    "Neptune, Güneş'in etrafında milyonlarca tur attı. Hiçbirinde onu kimse karşılamadı.",
    "Neptune'nin dönmeye gücü vardır fakat gidecek bir yeri yoktur.",
    "Neptune'nin sonsuz bir sabrı vardır fakat beklediği bir şey yoktur.",
    "Neptune eksi iki yüz derecede şikâyet etmeden dönüyor.",
    "Neptune'nin bir yılı yüz altmış beş yıl sürer. Bir insan ömrü, onun yarım yılıdır.",
    "Neptune'de seksen yıl yaşasan ilk yaş gününü bile kutlayamazdın.",
    "Neptune'de bir mevsim kırk yıl sürer. Bir ömürde ancak iki mevsim görürsün.",
    "Neptune 1846'da keşfedildi, ilk turunu ise 2011'de tamamladı. Bazı yolculuklar çok uzun sürer.",
    "Neptune acele etmez. Yüz altmış beş yılda bir tur atmak da bir hızdır.",
    "Neptune, Güneş'e dört buçuk milyar kilometre uzakta. Yine de onun etrafında dönmeyi bırakmadı.",
    "Mesafe çekimi bitirmez. Neptune bunu dört buçuk milyar kilometreden biliyor.",
    "Güneş, Neptune'ye ışığını zor yetiştirir ama çekimini hiç esirgemez.",
    "Güneş'in ışığı Neptune'ye dört saatte ulaşır. Neptune bu gecikmeye çoktan alıştı.",
    "Neptune'nin gökyüzünde Güneş küçük, parlak bir noktadır. Uzaktan her şey küçük görünür.",
    "Neptune'de öğle vakti bile alacakaranlık gibidir.",
    "Neptune'nin güneşi vardır fakat ısıtacak kadar yakın değildir.",
    "Belki de Neptune soğuk değildir, sadece sıcaklıktan uzak kalmaya alışmıştır.",
    "Belki de Neptune uzak değildir, biz yeterince yaklaşmadık.",
    "Neptune, Güneş sisteminin en uzak kapısında nöbet tutar. Gelen giden olmasa da nöbeti bırakmaz.",
    "2006'da Pluto gezegenlikten çıkarılınca Neptune resmen son gezegen oldu. Unvanlar bazen başkasının kaybıyla gelir.",
    "Neptune sekizinci gezegen. Hep sayılır ama en son sayılır.",
    "Neptune'nin başlangıçta Güneş'e daha yakın oluştuğu, sonradan uzağa göç ettiği düşünülür. Her uzaklık bir seçim değildir.",
    "Neptune'nin ardında buzdan küçük dünyalar ve sessizlik var. O yine de yerinden kalkmaz.",
    "Neptune: dört buçuk milyar kilometrelik bir yalnızlık.",
    "Pluto'nun yörünge ritmini Neptune şekillendirir. Sessizlik, etkisizlik demek değildir.",
    "Pluto bazen Neptune'nin yörüngesinin içine girer ama ikisi hiç çarpışmaz. Doğru ritim, yakınlığı korur.",
    "Neptune'nin derinliklerine elmas yağdığı söylenir. Toplayacak kimsesi yok.",
    "Elmaslar yağıyor ama onları tutacak bir yüzey yok. Hepsi daha derine düşüyor.",
    "Elmas, istenmedikçe sadece sıkışmış karbondur. Neptune bunu iyi bilir.",
    "Neptune zengindir fakat bu zenginliği paylaşacak kimsesi yoktur.",
    "İçi elmas dolu bir gezegen dışarıdan sadece soğuk ve mavi görünür.",
    "Neptune'de elmas yağıyor, ıslanacak kimse yok.",
    "Neptune'nin değerini bilen çok, ona ulaşan yok.",
    "Elmas yağan bir gezegen bile yalnız kalabiliyor. Demek ki zenginlik kimseyi kalabalık yapmıyor.",
    "Baskı elmas yapar derler. Neptune bunu gerçekten yaşıyor.",
    "Neptune, Uranüs'ten küçüktür ama daha ağırdır. Değer boyutta değil, yoğunluktadır.",
    "Neptune'ye buz devi derler. İçindeki \"buz\" ise kaynayan bir sıvıdır. Etiketler kimseyi tam anlatmaz.",
    "Neptune'nin rüzgârı saatte 2000 kilometreye varan hızlarla eser. Uçuracak tek bir yaprak bile yok.",
    "Güneş sisteminin en şiddetli rüzgârları Neptune'de eser. Duyan yok.",
    "Güneş sisteminin en hızlı rüzgârı bile hep aynı gezegenin çevresinde döner.",
    "Neptune'nin fırtınaları vardır fakat dinleyen bir kulağı yoktur.",
    "Dünya kadar büyük bir fırtına Neptune'de çıktı ve sessizce söndü. Büyük şeyler çoğu zaman gürültüsüz biter.",
    "Fırtınalar gelir geçer, Neptune mavi kalır.",
    "En sert rüzgâr, en uzak gezegende. Belki de yalnızlık sertleştirir.",
    "Neptune'nin dışı eksi iki yüz derece, içi binlerce derece. Soğuk görünmesi soğuk olduğu anlamına gelmez.",
    "Neptune, Güneş'ten aldığından fazla ısı yayar. Isınmaya gelen olmasa da.",
    "Neptune'nin kalbinde Dünya kadar bir çekirdek olduğu düşünülür. En uzaktaki bile içinde bir dünya taşır.",
    "Dışı soğuk, içi sıcak, rüzgârı sert: Neptune bazı insanlara çok benziyor.",
    "Neptune hava durumu: sert rüzgâr, hafif elmas yağışı, kalıcı yalnızlık.",
    "Neptune'de ev bakıyorsan: yüzey yok, komşu yok, rüzgâr saatte 2000 kilometre.",
    "Neptune'yi önce hesap buldu, sonra teleskop. Varlığı, görülmesini beklemedi.",
    "Neptune'yi görmeden önce biri onun orada olduğunu hesapladı. Herkes bu kadar şanslı değil.",
    "Neptune'yi önce Uranüs'ün yörüngesindeki sapmalar ele verdi. Kendini göstermeden, etkisiyle fark edilmek mümkün.",
    "Galileo muhtemelen Neptune'yi gördü ve sıradan bir yıldız sandı. İlk bakış, her zaman doğru bakış değildir.",
    "Neptune 1846'da bulundu. Ondan önceki dört buçuk milyar yıl boyunca da oradaydı.",
    "Neptune'yi çıplak gözle göremezsin. Var olduğuna ya inanırsın ya da teleskop alırsın.",
    "Büyük olmak, fark edilmek demek değildir. Neptune, Dünya'nın on yedi katı kütlede ama çıplak gözle görünmez.",
    "Triton, Neptune'nin tersine döner. Herkesle aynı yöne gitmek zorunda değilsin.",
    "Triton her geçen yıl Neptune'ye biraz daha yaklaşıyor. Her yakınlık kavuşma değildir, bazısı parçalanmayla biter.",
    "Milyarlarca yıl sonra Triton parçalanıp Neptune'ye yeni bir halka olabilir. Bazı sonlar, sevileni sararak gelir.",
    "Triton'un Neptune'ye sonradan yakalandığı düşünülür. Bazı aidiyetler yerçekimiyle olur.",
    "Triton eksi 235 derecedir ve yine de içinden azot fışkırır. Donmak, bitmek demek değilmiş.",
    "Nereid, Neptune'ye bazen yaklaşır, bazen neredeyse kaybolur. Yörüngesi bile bir türlü karar veremez.",
    "Neptune yalnız sanılıyordu. Bulunmasından on yedi gün sonra yanında Triton çıktı.",
    "Neptune'nin çevresinde uydular dönüyor ama hiçbiri ona dokunmuyor. Yakınlık bazen bir mesafe biçimidir.",
    "Neptune'nin küçük uydusu Hippocamp'ın, daha büyük bir uydudan kopan bir parça olduğu düşünülür. Kırılmak bazen yeni bir başlangıçtır.",
    "Neptune'nin de halkaları var. Sadece Satürn gibi gösteriş yapmıyor.",
    "Neptune'nin halkaları soluk ve karanlık. Yine de oradalar. Her şey parlamak zorunda değil.",
    "Neptune'nin halkaları, 1989'dan sonra ilk kez 2022'de James Webb ile bu kadar net görüldü. Bakan olmasa da oradaydılar.",
    "Neptune'nin mavisi bir hüzün değil, metanın ışığı süzmesidir. Yine de hüzünlü durur.",
    "Neptune'nin güzel bir mavisi vardır fakat bunu ona söyleyecek kimsesi yoktur.",
    "Kimse görmese de güzel olunabilir. Neptune bunun mavi kanıtı.",
    "Neptune'ye bakan yok diye mavisi solmadı.",
    "Neptune ışığını Güneş'ten alır ama mavisi kendinindir.",
    "Neptune'de dibe vurmak diye bir şey yoktur, sadece daha derine düşersin.",
    "Neptune'nin basacak bir yüzeyi bile yok. Gelenin kalabileceği bir yer olmadı.",
    "Deniz tanrısının adını taşıyan gezegen, denizini yüzeyde değil, derinlerinde saklıyor.",
    "Neptune'nin kutup ışıkları kutuplarda değil. Her şey olması gereken yerde olmak zorunda değil.",
    "Neptune'nin manyetik alanı merkezden kaymıştır. Kusursuz hizalı olan yok.",
    "Neptune'de Dünya'dakinden biraz daha ağır olurdun. Yalnızlık da bunu yapar.",
    "Neptune'de her on altı saatte bir şafak söker. Güneş'ten bu kadar uzakta bile gün doğuyor.",
    "Neptune uzaktan bir nokta, yakından bir fırtınadır. Çoğumuz hep uzaktan baktık.",
    "Bazı insanlar Neptune gibidir: değerli, uzak ve fazla sessiz.",
    "Neptune gibi olmak: kimse bakmasa da yörüngeni terk etmemek.",
    "Güneş'e en uzak gezegen bile onu terk etmedi. Bazen sevmek, yörüngede kalmaktır.",
    "Görülmeyen de yörüngesini korur.",
    "Belki de Neptune'nin yalnızlığı onun değil, bizim bakışımızdadır. Etrafında uyduları, halkaları, fırtınaları var.",
    "Neptune'ye gitmek imkânsız değil, sadece kimsenin önceliği değil."
  ];

  const ROTATION_INTERVAL_MS = 8500;
  const TRANSITION_DURATION_MS = 460;
  const STORAGE_KEY_DECK = 'neptune_topbar_quote_deck_v2';
  const STORAGE_KEY_POS = 'neptune_topbar_quote_pos_v2';

  function escapeHtml(str) {
    return String(str || '')
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;')
      .replace(/'/g, '&#39;');
  }

  /**
   * Metin içindeki tüm "Neptune" kelimelerini güvenli biçimde
   * havalı Neptune mavisi (.neptune-quote-highlight) span'ı ile sarar.
   */
  function formatQuoteWithNeptuneHighlight(quote) {
    const safe = escapeHtml(quote);
    return safe.replace(/Neptune/g, '<span class="neptune-quote-highlight">Neptune</span>');
  }

  function buildShuffledIndices(length, lastIndex) {
    const indices = Array.from({ length }, (_, i) => i);
    for (let i = indices.length - 1; i > 0; i--) {
      const j = Math.floor(Math.random() * (i + 1));
      const tmp = indices[i];
      indices[i] = indices[j];
      indices[j] = tmp;
    }
    if (indices.length > 1 && indices[0] === lastIndex) {
      const swapIdx = 1 + Math.floor(Math.random() * (indices.length - 1));
      const first = indices[0];
      indices[0] = indices[swapIdx];
      indices[swapIdx] = first;
    }
    return indices;
  }

  function loadPersistentState(totalQuotes) {
    if (typeof localStorage === 'undefined') {
      return { deck: buildShuffledIndices(totalQuotes, -1), pos: 0 };
    }
    try {
      const rawDeck = localStorage.getItem(STORAGE_KEY_DECK);
      const rawPos = localStorage.getItem(STORAGE_KEY_POS);
      if (rawDeck) {
        const parsedDeck = JSON.parse(rawDeck);
        const pos = parseInt(rawPos, 10) || 0;
        if (Array.isArray(parsedDeck) && parsedDeck.length === totalQuotes && pos >= 0 && pos < totalQuotes) {
          return { deck: parsedDeck, pos };
        }
      }
    } catch {}
    const newDeck = buildShuffledIndices(totalQuotes, -1);
    savePersistentState(newDeck, 0);
    return { deck: newDeck, pos: 0 };
  }

  function savePersistentState(deck, pos) {
    if (typeof localStorage === 'undefined') return;
    try {
      localStorage.setItem(STORAGE_KEY_DECK, JSON.stringify(deck));
      localStorage.setItem(STORAGE_KEY_POS, String(pos));
    } catch {}
  }

  function initTopbarQuotes() {
    if (typeof document === 'undefined') return;
    const tickerEl = document.getElementById('topbar-quote-ticker');
    const textEl = document.getElementById('topbar-quote-text');
    if (!tickerEl || !textEl) return;

    if (window.__neptuneQuotesInitialized) return;
    window.__neptuneQuotesInitialized = true;

    const state = loadPersistentState(NEPTUNE_QUOTES.length);
    let isHovered = false;
    let isTransitioning = false;
    let timerId = null;

    /**
     * Tüm 111 söz söylenmeden aynı sözü ASLA 2 kere söylemez.
     * Sıra rastgele karıştırılmış deste (Fisher-Yates) üzerinden ilerler.
     * Destedeki tüm sözler bittiğinde yeni bir rastgele sıra oluşturulur.
     */
    function pickNextQuoteIndex() {
      if (state.pos >= state.deck.length) {
        const lastIndex = state.deck[state.deck.length - 1];
        state.deck = buildShuffledIndices(NEPTUNE_QUOTES.length, lastIndex);
        state.pos = 0;
      }
      const quoteIndex = state.deck[state.pos++];
      savePersistentState(state.deck, state.pos);
      return quoteIndex;
    }

    function renderQuoteImmediate(index) {
      const quote = NEPTUNE_QUOTES[index] || NEPTUNE_QUOTES[0];
      textEl.innerHTML = formatQuoteWithNeptuneHighlight(quote);
      textEl.setAttribute('title', quote);
      textEl.classList.remove('is-leaving', 'is-entering');
      textEl.classList.add('is-visible');
    }

    function transitionToNextQuote() {
      if (isTransitioning || document.hidden) return;
      isTransitioning = true;
      const nextIndex = pickNextQuoteIndex();
      const nextQuote = NEPTUNE_QUOTES[nextIndex] || NEPTUNE_QUOTES[0];

      textEl.classList.remove('is-visible', 'is-entering');
      textEl.classList.add('is-leaving');

      setTimeout(() => {
        textEl.innerHTML = formatQuoteWithNeptuneHighlight(nextQuote);
        textEl.setAttribute('title', nextQuote);
        textEl.classList.remove('is-leaving');
        textEl.classList.add('is-entering');

        requestAnimationFrame(() => {
          requestAnimationFrame(() => {
            textEl.classList.remove('is-entering');
            textEl.classList.add('is-visible');
            setTimeout(() => {
              isTransitioning = false;
            }, TRANSITION_DURATION_MS);
          });
        });
      }, TRANSITION_DURATION_MS);
    }

    function scheduleNext() {
      if (timerId) clearInterval(timerId);
      timerId = setInterval(() => {
        if (!isHovered && !document.hidden) {
          transitionToNextQuote();
        }
      }, ROTATION_INTERVAL_MS);
    }

    textEl.addEventListener('mouseenter', () => {
      isHovered = true;
    });

    textEl.addEventListener('mouseleave', () => {
      isHovered = false;
    });

    textEl.addEventListener('click', (e) => {
      e.stopPropagation();
      transitionToNextQuote();
      scheduleNext();
    });

    // İlk sözü hemen desteden sıradaki rastgele söz olarak göster
    const initialIndex = pickNextQuoteIndex();
    renderQuoteImmediate(initialIndex);
    scheduleNext();
  }

  if (typeof module !== 'undefined' && module.exports) {
    module.exports = {
      NEPTUNE_QUOTES,
      formatQuoteWithNeptuneHighlight,
      buildShuffledIndices,
      loadPersistentState,
      savePersistentState,
      initTopbarQuotes
    };
  }

  if (typeof window !== 'undefined') {
    window.__neptuneTopbarQuotes = {
      NEPTUNE_QUOTES,
      formatQuoteWithNeptuneHighlight,
      initTopbarQuotes
    };
    if (document.readyState === 'loading') {
      document.addEventListener('DOMContentLoaded', initTopbarQuotes, { once: true });
    } else {
      initTopbarQuotes();
    }
  }
})();
