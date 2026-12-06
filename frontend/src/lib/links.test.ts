// Discord link tests. All invite codes are made up.

import { describe, expect, it } from 'vitest';

import { discordLinks } from './links';

/** The part for an invite shown as `address`. */
function invite(address: string) {
  return { text: address, href: `https://${address}` };
}

describe('discordLinks', () => {
  it('leaves text without invites alone', () => {
    expect(discordLinks('Casual club, ask about our discord')).toEqual([
      { text: 'Casual club, ask about our discord' },
    ]);
    expect(discordLinks('')).toEqual([]);
  });

  it('links every invite form, shown as a clean address', () => {
    const cases: [string, string][] = [
      ['discord.gg/example', 'discord.gg/example'],
      ['https://discord.gg/example', 'discord.gg/example'],
      ['http://www.discord.gg/example', 'discord.gg/example'],
      ['https://discord.com/invite/example', 'discord.com/invite/example'],
      ['discordapp.com/invite/example', 'discordapp.com/invite/example'],
      ['DSC.GG/Example', 'dsc.gg/Example'],
    ];
    for (const [text, address] of cases) {
      expect(discordLinks(text)).toEqual([invite(address)]);
    }
  });

  it('keeps the text around invites', () => {
    expect(discordLinks('Join discord.gg/abc-123! Or dsc.gg/xyz.')).toEqual([
      { text: 'Join ' },
      invite('discord.gg/abc-123'),
      { text: '! Or ' },
      invite('dsc.gg/xyz'),
      { text: '.' },
    ]);
  });

  it('cleans up fullwidth invites', () => {
    expect(discordLinks('comp branch！ 8m／day ｜discord．gg／madeup')).toEqual([
      { text: 'comp branch！ 8m／day ｜' },
      invite('discord.gg/madeup'),
    ]);
    const cases: [string, string][] = [
      ['ｈｔｔｐｓ：／／ｄｉｓｃｏｒｄ．ｃｏｍ／ｉｎｖｉｔｅ／ＡＢＣ', 'discord.com/invite/ABC'],
      ['discord。gg/madeup', 'discord.gg/madeup'],
      ['ｄｓｃ｡ｇｇ／ｍａｄｅｕｐ－１', 'dsc.gg/madeup-1'],
    ];
    for (const [text, address] of cases) {
      expect(discordLinks(text)).toEqual([invite(address)]);
    }
  });

  it('ends a fullwidth invite at the next word', () => {
    expect(discordLinks('discord．gg／madeup　毎日ログイン')).toEqual([
      invite('discord.gg/madeup'),
      { text: '　毎日ログイン' },
    ]);
  });

  it('ignores addresses with no code', () => {
    expect(discordLinks('discord.gg/ and dsc.gg')).toEqual([{ text: 'discord.gg/ and dsc.gg' }]);
  });
});
