/** A run of a club description: plain text, or a Discord invite and the address it opens. */
export type CommentPart = { text: string; href?: string };

// discord.gg/code, discord.com/invite/code, discordapp.com/invite/code and dsc.gg/code, with or
// without https:// and www. Matched against the NFKC form, so `。` also counts as a dot.
const INVITE =
  /(?:https?:\/\/)?(?:www[.。])?(discord[.。]gg|discord(?:app)?[.。]com\/invite|dsc[.。]gg)\/([a-z0-9-]+)/gi;

/**
 * Splits a club description so its Discord invites can be shown as links. Fullwidth forms such as
 * `discord．gg／code` count too; an invite's text is its cleaned-up address, such as `discord.gg/code`.
 */
export function discordLinks(text: string): CommentPart[] {
  // The NFKC form, with where each of its code units starts in `text`.
  let normal = '';
  const origin: number[] = [];
  let at = 0;
  for (const char of text) {
    const folded = char.normalize('NFKC');
    normal += folded;
    origin.push(...Array<number>(folded.length).fill(at));
    at += char.length;
  }
  origin.push(text.length);

  const parts: CommentPart[] = [];
  let last = 0;
  for (const match of normal.matchAll(INVITE)) {
    const [whole, host = '', code = ''] = match;
    const start = origin[match.index] ?? text.length;
    const end = origin[match.index + whole.length] ?? text.length;
    if (start > last) {
      parts.push({ text: text.slice(last, start) });
    }
    const address = `${host.toLowerCase().replaceAll('。', '.')}/${code}`;
    parts.push({ text: address, href: `https://${address}` });
    last = end;
  }
  if (last < text.length) {
    parts.push({ text: text.slice(last) });
  }
  return parts;
}
