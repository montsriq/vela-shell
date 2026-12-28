// Оставляем исходные вкладки и iframe на месте: перенос iframe сбрасывает плеер.
(() => {
    if (window !== window.top) return;
    const install = () => {
        const player = document.querySelector('.page__player.tabs-block, .pmovie__player.tabs-block, .player-block');
        if (!player?.querySelector('.tabs-block__select, .player-tabs')) return;
        const pane = '.tabs-block__content:not(#trailer-block, #trailerskp-ajax), .player-wrap';
        const media = [...player.querySelectorAll(pane)].map(el => el.querySelector('iframe, video-player'));
        if (!media.some(Boolean)) return;

        const css = document.createElement('style');
        css.textContent = `
            html:has([data-vela-player]) { overflow:hidden !important; }
            body:has([data-vela-player]) { overflow:hidden !important; visibility:hidden !important; }
            main:has([data-vela-player]) { backdrop-filter:none !important; }
            [data-vela-player] {
                position:fixed !important; inset:0 !important; z-index:2147483647 !important;
                width:100vw !important; height:100dvh !important; max-width:none !important;
                margin:0 !important; padding:0 !important; border:0 !important; border-radius:0 !important;
                visibility:visible !important; display:flex !important; flex-direction:column !important; flex-wrap:nowrap !important;
                gap:0 !important; background:black !important;
            }
            [data-vela-player] :is(.page__complaint, .page__player-bottom, .pmovie__player-bottom, .ya-share2) {
                display:none !important;
            }
            [data-vela-player] :is(.page__player-controls, .pmovie__player-controls, .player-tabs) {
                flex:none !important; width:100% !important; min-height:0 !important; height:auto !important;
                margin:0 !important; padding:6px !important; box-sizing:border-box !important;
                background:var(--vela-bg, #202020) !important;
            }
            [data-vela-player] :is(.tabs-block__select, .player-tabs) {
                display:flex !important; gap:4px !important; flex-wrap:wrap !important;
                justify-content:center !important; margin:0 !important;
            }
            [data-vela-player] :is(.tabs-block__select, .player-tabs) > * {
                flex:none !important; width:auto !important; min-width:0 !important;
                display:flex !important; align-items:center !important; padding:0 10px !important;
                height:32px !important; margin:0 !important; border:0 !important; border-radius:9.5px !important;
                background:transparent !important; color:var(--vela-text, white) !important;
                font:400 13px/1 var(--vela-font, "Segoe UI"), sans-serif !important;
                box-shadow:none !important; text-transform:none !important; cursor:pointer;
            }
            [data-vela-player] :is(.tabs-block__select, .player-tabs) > :hover {
                background:var(--vela-panel, #2a2a2a) !important;
            }
            [data-vela-player] :is(.tabs-block__select, .player-tabs) > :is(.is-active, .active) {
                background:var(--vela-hover, #333) !important; font-weight:600 !important;
            }
            [data-vela-player] :is(.tabs-block__select, .player-tabs) > :focus-visible {
                outline:2px solid var(--vela-accent, #60cdff) !important;
            }
            [data-vela-player] :is(.tabs-block__content, .player-wrap) {
                flex:1 1 0 !important; min-height:0 !important; height:auto !important;
                width:100% !important; max-height:none !important; margin:0 !important;
                padding:0 !important; aspect-ratio:auto !important;
            }
            [data-vela-player] :is(.tabs-block__content, .player-wrap) > :is(iframe, video-player, #cdnvideohubvideoplayer, .ratio) {
                display:block !important; width:100% !important; height:100% !important;
                max-height:none !important; margin:0 !important; border-radius:0 !important;
            }
        `;
        player.dataset.velaPlayer = '';
        document.head.append(css);
        for (const tab of player.querySelectorAll('.tabs-block__select > span')) {
            tab.tabIndex = 0;
            tab.setAttribute('role', 'button');
            tab.addEventListener('keydown', event => {
                if (event.key !== 'Enter' && event.key !== ' ') return;
                event.preventDefault();
                tab.click();
            });
        }

        // Переключаем только знакомые варианты разметки с проверенным запасным плеером.
        const [first, second, third] = media;
        const buttons = player.querySelectorAll('.tabs-block__select > button');
        const custom = first?.tagName === 'VIDEO-PLAYER';
        const duplicate = first?.tagName === 'IFRAME' && first.getAttribute('src') === second?.getAttribute('src');
        let fallback;
        if (location.hostname === 'www.zetflix.club' && (custom || duplicate) &&
            (second?.getAttribute('src') === '' || second?.src?.startsWith('https://api.datavex.ws/embed/movie/')) &&
            third?.src?.startsWith('https://tories.as.alloeclub.com/') &&
            /^3\s+плеер$/i.test(buttons[2]?.textContent.trim())) fallback = buttons[2];
        if (location.hostname === 'lordfilm.vc' && custom && second?.src?.startsWith('https://aurora.stloadi.live/') &&
            /^Запасной плеер$/i.test(buttons[1]?.textContent.trim())) fallback = buttons[1];
        if (!fallback) return;

        // Обработчики сайта подключаются после DOMContentLoaded. Ручной выбор всегда важнее.
        const select = () => {
            if (!player.querySelector('.tabs-block__select .is-active')) return;
            ready.disconnect();
            if (buttons[0].classList.contains('is-active')) fallback.click();
        };
        const ready = new MutationObserver(select);
        const bar = buttons[0].parentElement;
        ready.observe(bar, { subtree:true, attributes:true, attributeFilter:['class'] });
        bar.addEventListener('click', () => ready.disconnect(), { capture:true, once:true });
        select();
    };
    if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', install, { once:true });
    else install();
})();
