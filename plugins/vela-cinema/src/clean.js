// Документы сайта и встроенных плееров. Не трогаем кнопки выбора серий и озвучки.
(catalog => {
    const install = () => {
        if (!document.documentElement) return;
        const style = document.createElement('style');
        style.textContent = `
            #vid_vpaut_div, [vid_vpaut_pl], #vid_inpage_div, [vid_inpage_pl], ins.adsbygoogle, [id^="yandex_rtb_"],
            .ad-banner, .adsbygoogle, .ad-slot, .adv-block, .adfox, .banner-ads,
            iframe[src*="doubleclick.net/"], a[href*="://lords.kim/"], a[href*="://allserial.org/"]
            { display:none !important; }
        `;
        if (window === window.top && /lordfilm|zetflix/.test(location.hostname)) {
            document.documentElement.dataset.vela = location.hostname.includes("lordfilm") ? "lord" : "zet";
            style.textContent += catalog;
        }
        document.documentElement.append(style);
    };
    if (document.documentElement) install();
    else document.addEventListener('DOMContentLoaded', install, { once: true });
})
