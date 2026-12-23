// This is the Debian specific preferences file for Firefox ESR
// You can make any change in here, it is the purpose of this file.
// You can, with this file and all files present in the
// /etc/firefox-esr directory, override any preference you can see in
// about:config.
//
// Note that pref("name", value, locked) is allowed in these
// preferences files if you don't want users to be able to override
// some preferences.

pref("extensions.update.enabled", true);

// Use LANG environment variable to choose locale
pref("intl.locale.requested", "");

// Disable default browser checking.
pref("browser.shell.checkDefaultBrowser", false);

// Disable openh264.
pref("media.gmp-gmpopenh264.enabled", false);

// Default to classic view for about:newtab
pref("browser.newtabpage.enhanced", false, sticky);

// Disable health report upload
pref("datareporting.healthreport.uploadEnabled", false);

// Default to no suggestions in the urlbar. This still brings a panel asking
// the user whether they want to opt-in on first use.
pref("browser.urlbar.suggest.searches", false);

// Elogos OS: local start page as homepage AND new-tab page, no
// first-run page, no telemetry. Homepage/startup are defaults, NOT
// locked (v28-v31 locked them, so users could not change their
// homepage or session-restore choice; policies.json also said
// Locked:false, contradicting the lock). Only telemetry/sponsored
// prefs stay locked. New-tab: browser.newtab.url is dead in
// ESR 153 (AboutNewTab only honours the extension/autoconfig
// setter), so elogos.cfg sets AboutNewTab.newTabURL via autoconfig
// (defaults/pref/elogos-autoconfig.js) to the same start page.
pref("browser.startup.homepage", "file:///usr/share/chess-os/browser/start.html");
pref("browser.startup.page", 1);
pref("browser.startup.homepage_override.mstone", "ignore");
pref("browser.sessionstore.resume_from_crash", false);
pref("datareporting.policy.dataSubmissionEnabled", false);
pref("toolkit.telemetry.enabled", false, locked);
pref("browser.newtabpage.activity-stream.showSponsored", false, locked);
pref("browser.newtabpage.activity-stream.feeds.telemetry", false, locked);

// Elogos OS v29: browser.tabs.inTitlebar=0 (never draw tabs in titlebar;
// drawInTitlebar is not a pref in ESR 153 - verified in omni.ja
// browser-customtitlebar.js). Use system (KWin Aurorae ChessOS) titlebar so
// Firefox gets the same Mac red/yellow/green buttons as every other
// window, instead of its own grey GTK buttons. Not locked: users can
// re-enable tabs-in-titlebar in Customize.
pref("browser.tabs.inTitlebar", 0);
