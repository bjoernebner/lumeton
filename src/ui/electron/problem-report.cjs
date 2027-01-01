'use strict';

// A problem as a filled-in issue on GitHub. Lumeton sends nothing itself, the user submits it in the browser.

const ISSUES = 'github.com/bjoernebner/lumeton/issues';
/**
 * Windows opens links of up to 2081 characters. GitHub takes about 4500 from a user who is signed out, because
 * the link of its sign-in page holds this one, encoded a second time.
 */
const LONGEST_LINK = 2000;
const LONGEST_TITLE = 100;
/** Stands first in the text field on GitHub and does not show in the issue. */
const CUT_NOTE =
  '<!-- This report is cut to fit the link. The whole one is in your clipboard: paste it over this text. -->\n\n';

/**
 * An absolute path to a file of the user, but not to the prefs file. It reaches to the last ending in the
 * line, because names hold spaces.
 */
const USER_FILE =
  /(?<![\p{L}\p{N}.~_:/\\-])(?:file:\/\/|[a-z]:[\\/]|[\\/])[^\n]*\.(lum(?:ctrl|fx|stage|type)?|gdtf|qxf|lightkeyfxt|(?<![\\/]prefs\.)json|wav|mp3)\b/giu;
/** The home folder of anybody, also in the short form of Windows (`C:\Users\BJRNEB~1`). */
const ANY_HOME =
  /(?:(?:[a-z]:)?[\\/]+users|(?:[\\/]var)?[\\/]home)[\\/]+(?:[^\\/\n"':]+(?=[\\/])|[^\\/\s"':]+)/gi;
const WEB_HOST = /(\b(?:https?|wss?):\/\/)(?!127\.0\.0\.1|localhost)(?:\[[^\]\s]*\]|[^\s/:"')]+)/gi;
const IP_ADDRESS = /\b(?!127\.0\.0\.1\b)(?:\d{1,3}\.){3}\d{1,3}\b/g;
const MAC_ADDRESS = /\b(?:[\da-f]{2}:){5}[\da-f]{2}\b/gi;
/** A DMXking stands there with its product text, so its serial number is the last word. */
const SERIAL_NUMBER =
  /(Enttec DMX USB Pro or DMXking|Enttec DMXIS|Enttec Open DMX USB|Eurolite USB-DMX512 PRO MK2|USB interface|DMXking [^:\n]+?) (?!on )[^\s:]+(?=:| is | has | on )/g;
/** A Mac names the port of a USB interface after its serial number. */
const MAC_PORT = /(\/dev\/cu\.[a-z]+-)[^\s:]+/gi;

/** A folder with either separator, and as it stands in a `file://` address. */
function folderPattern(folder) {
  const names = folder.split(/[\\/]+/).filter(Boolean);
  const spelled = names.map((name) => {
    const spellings = [name, encodeURI(name), encodeURIComponent(name)].map((text) =>
      RegExp.escape(text),
    );
    return `(?:${spellings.join('|')})`;
  });
  const start = /^[\\/]*/.exec(folder)[0].replaceAll(/[\\/]/g, '[\\\\/]');
  return new RegExp(`${start}${spelled.join('[\\\\/]+')}(?![\\p{L}\\p{N}_-])`, 'giu');
}

/**
 * Without what tells who the user is: folders, files and addresses. The names of devices stay, because the
 * fault may lie there.
 */
function withoutPrivate(text, { home, app }) {
  return text
    .replace(USER_FILE, '[file].$1')
    .replace(folderPattern(app), '[app]')
    .replace(folderPattern(home), '~')
    .replace(ANY_HOME, '~')
    .replace(WEB_HOST, '$1[address]')
    .replace(IP_ADDRESS, '[address]')
    .replace(MAC_ADDRESS, '[address]')
    .replace(SERIAL_NUMBER, '$1 [serial number]')
    .replace(MAC_PORT, '$1[serial number]');
}

function codeBlock(text) {
  return `\`\`\`\n${text}\n\`\`\``;
}

/** The issue template has the same sections. */
function issueText({ reason, system, log }) {
  const sections = [
    ['What were you doing?', ''],
    ['What went wrong?', reason ? codeBlock(reason) : ''],
    ['System', system],
    ['Log', codeBlock(log.join('\n'))],
  ];
  return sections.map(([heading, text]) => `### ${heading}\n\n${text}\n`).join('\n');
}

function issueLink(title, body) {
  const query = new URLSearchParams(title === null ? { body } : { title, body });
  return `https://${ISSUES}/new?${query}`;
}

/**
 * The whole report, and the link that opens it as a new issue. Where the report is too long for a link, the
 * link holds the end of the log.
 * @param {{ reason: string | null, system: string, log: string[] }} problem `reason` is null without a crash.
 * @param {{ home: string, app: string }} folders
 */
function newIssue(problem, folders) {
  const known = {
    system: problem.system,
    reason: problem.reason === null ? null : withoutPrivate(problem.reason, folders),
    log: problem.log.map((line) => withoutPrivate(line, folders)),
  };
  const title =
    known.reason === null ? null : `Crash: ${known.reason.split('\n')[0]}`.slice(0, LONGEST_TITLE);
  const report = issueText(known);
  let link = issueLink(title, report);
  const cut = { ...known, reason: known.reason?.slice(0, LONGEST_LINK) };
  while (link.length > LONGEST_LINK && (cut.log.length > 0 || cut.reason)) {
    if (cut.log.length > 0) cut.log = cut.log.slice(1);
    else cut.reason = cut.reason.slice(0, -20);
    link = issueLink(title, CUT_NOTE + issueText(cut));
  }
  return { link, report };
}

module.exports = { ISSUES, newIssue };
