/* ============================================================
   DW Notifications — js/components/notifications.js
   ------------------------------------------------------------
   Bell badge + dropdown anchored to the bell, and the same
   item list rendered into a full notifications page.

   USAGE
     DW.notifications.init([
       { icon: 'i-receive', tone: 'in',  title: 'Salary received',
         body: 'Your salary of EGP 12,500 was deposited.', time: '2h ago', unread: true },
       { icon: 'i-bell', tone: '', title: 'Security alert',
         body: '…', time: '3d ago', unread: false }
     ]);
     DW.notifications.add({ icon: 'i-send', title: 'Send money', body: '…', time: 'Now', unread: true });
     DW.notifications.markAll();

   MARKUP CONTRACT
     Toggle:  <button data-notif-toggle="panelId" aria-haspopup="true"
                     aria-expanded="false" aria-controls="panelId">
                …bell svg… <span class="dw-notif-badge" data-notif-badge>3</span>
              </button>
     Panel:   <section class="dw-notif-panel is-hidden" id="panelId" tabindex="-1">
                <ul class="dw-notif-list" data-notif-list></ul>
                <p class="dw-notif-empty is-hidden" data-notif-empty>…</p>
              </section>
     Page:    another [data-notif-list] anywhere renders the same items.
     Mark-all buttons: [data-notif-markall] (any number).
   BEHAVIOR: item click marks read; outside click / Escape closes
   (focus returns to the toggle); badge syncs across all badges.
   Icon references use <use href="#iconId"> from your SVG sprite.
   Styles: css/components/notifications.css (+ header.css).
   ============================================================ */
(function () {
  'use strict';
  window.DW = window.DW || {};

  var items = [];
  var openPanel = null;
  var lastToggle = null;
  var initialized = false;

  function buildItem(n) {
    var li = document.createElement('li');
    var b = document.createElement('button');
    b.type = 'button';
    b.className = 'dw-notif-item' + (n.unread ? '' : ' is-read');
    b.innerHTML =
      '<span class="dw-notif-ic' + (n.tone ? ' dw-notif-ic--' + n.tone : '') + '" aria-hidden="true">' +
        '<svg class="dw-ic"><use href="#' + n.icon + '"/></svg></span>' +
      '<span class="dw-notif-main"><span class="dw-notif-title"></span><span class="dw-notif-body"></span><span class="dw-notif-time"></span></span>' +
      '<span class="dw-notif-dot" aria-hidden="true"></span>';
    b.querySelector('.dw-notif-title').textContent = n.title || '';
    b.querySelector('.dw-notif-body').textContent = n.body || '';
    b.querySelector('.dw-notif-time').textContent = n.time || '';
    b.addEventListener('click', function () {
      if (n.unread) { n.unread = false; render(); }
    });
    li.appendChild(b);
    return li;
  }

  function render() {
    document.querySelectorAll('[data-notif-list]').forEach(function (list) {
      list.innerHTML = '';
      items.forEach(function (n) { list.appendChild(buildItem(n)); });
    });
    document.querySelectorAll('[data-notif-empty]').forEach(function (e) {
      e.classList.toggle('is-hidden', items.length > 0);
    });
    var unread = items.filter(function (n) { return n.unread; }).length;
    document.querySelectorAll('[data-notif-badge]').forEach(function (badge) {
      badge.textContent = String(unread);
      badge.classList.toggle('is-hidden', unread === 0);
    });
  }

  function setOpen(panel, toggle, open) {
    if (!panel) return;
    panel.classList.toggle('is-hidden', !open);
    if (toggle) toggle.setAttribute('aria-expanded', open ? 'true' : 'false');
    if (open) {
      render();
      openPanel = panel;
      lastToggle = toggle;
      panel.focus({ preventScroll: true });
    } else if (openPanel === panel) {
      openPanel = null;
    }
  }

  function init(initialItems) {
    items = Array.isArray(initialItems) ? initialItems.slice() : [];
    render();
    if (initialized) return;
    initialized = true;

    document.querySelectorAll('[data-notif-toggle]').forEach(function (btn) {
      btn.addEventListener('click', function (e) {
        e.stopPropagation();
        var panel = document.getElementById(btn.getAttribute('data-notif-toggle'));
        setOpen(panel, btn, panel.classList.contains('is-hidden'));
      });
    });
    document.querySelectorAll('[data-notif-markall]').forEach(function (btn) {
      btn.addEventListener('click', function () {
        items.forEach(function (n) { n.unread = false; });
        render();
        if (window.DW.toast) DW.toast.show(btn.getAttribute('data-toast') || 'All notifications marked as read.');
      });
    });
    document.addEventListener('click', function (e) {
      if (openPanel && !openPanel.contains(e.target)) {
        var t = lastToggle;
        setOpen(openPanel, t, false);
      }
    });
    document.addEventListener('keydown', function (e) {
      if (e.key === 'Escape' && openPanel) {
        var t = lastToggle;
        setOpen(openPanel, t, false);
        if (t) t.focus();
      }
    });
  }

  DW.notifications = {
    init: init,
    add: function (item) {
      items.unshift(Object.assign({ icon: 'i-bell', tone: '', title: '', body: '', time: '', unread: true }, item));
      render();
    },
    markAll: function () {
      items.forEach(function (n) { n.unread = false; });
      render();
    },
    render: render,
    setOpen: setOpen
  };
})();
