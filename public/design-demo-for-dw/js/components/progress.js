/* ============================================================
   DW Progress — js/components/progress.js
   ------------------------------------------------------------
   Page-level top progress bar and inline determinate bars.

   USAGE
     DW.topProgress.run(900);        // sweep, then complete+fade
     DW.topProgress.set(45);         // manual percentage
     DW.topProgress.finish();        // jump to 100% + fade
     DW.progress.animate(trackEl, 72);

     <div class="dw-progress dw-progress--goal" role="progressbar"
          aria-valuemin="0" aria-valuemax="100" aria-valuenow="0"
          data-dw-progress="72">
       <span class="dw-progress__bar"></span>
     </div>

   AUTO-INIT: [data-dw-progress] tracks animate to their value
   when scrolled into view (IntersectionObserver, once).
   The top bar element is created on demand — no markup needed.
   Styles: css/components/feedback.css.
   ============================================================ */
(function () {
  'use strict';
  window.DW = window.DW || {};

  /* ----- Page-top bar ----- */
  var timer = null;
  function barEl() {
    var wrap = document.querySelector('.dw-top-progress');
    if (!wrap) {
      wrap = document.createElement('div');
      wrap.className = 'dw-top-progress';
      wrap.setAttribute('aria-hidden', 'true');
      wrap.innerHTML = '<span class="dw-top-progress__bar"></span>';
      document.body.appendChild(wrap);
    }
    return wrap.querySelector('.dw-top-progress__bar');
  }
  function setTop(pct) {
    var b = barEl();
    b.style.opacity = '1';
    b.style.width = pct + '%';
  }
  function finishTop() {
    setTop(100);
    setTimeout(function () {
      var b = barEl();
      b.style.opacity = '0';
      setTimeout(function () { b.style.width = '0%'; }, 380);
    }, 260);
  }
  function runTop(duration) {
    clearInterval(timer);
    var start = Date.now();
    setTop(4);
    timer = setInterval(function () {
      var el = Date.now() - start;
      setTop(Math.min(88, 4 + (el / duration) * 84));
      if (el >= duration) { clearInterval(timer); finishTop(); }
    }, 40);
  }

  /* ----- Inline bars ----- */
  function animateProgress(track, pct) {
    if (!track) return;
    var bar = track.classList.contains('dw-progress__bar')
      ? track
      : track.querySelector('.dw-progress__bar');
    if (!bar) return;
    var host = track.classList.contains('dw-progress') ? track : track.parentElement;
    if (host && host.classList.contains('dw-progress')) {
      host.setAttribute('aria-valuenow', String(Math.round(pct)));
    }
    requestAnimationFrame(function () { bar.style.width = pct + '%'; });
  }
  function initTracks() {
    var tracks = document.querySelectorAll('[data-dw-progress]');
    if (!('IntersectionObserver' in window)) {
      tracks.forEach(function (t) { animateProgress(t, parseFloat(t.dataset.dwProgress) || 0); });
      return;
    }
    var io = new IntersectionObserver(function (entries) {
      entries.forEach(function (e) {
        if (e.isIntersecting) {
          animateProgress(e.target, parseFloat(e.target.dataset.dwProgress) || 0);
          io.unobserve(e.target);
        }
      });
    }, { threshold: 0.35 });
    tracks.forEach(function (t) { io.observe(t); });
  }

  DW.topProgress = { run: runTop, finish: finishTop, set: setTop };
  DW.progress = { animate: animateProgress };

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', initTracks);
  } else {
    initTracks();
  }
})();
