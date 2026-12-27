import { describe, expect, it } from 'vitest'
import { plainText, recordingLabels, resourceURL, type Section } from './reader'

const media = (path: string, label = 'audio') => ({ path, label })
const section: Section = {
  name: 'CALD4', pronunciation: '', part: '', images: [],
  audio: [media('ukldriv003.spx'), media('lead_08_00.spx'), media('ukldriv004.spx'), media('lead_01_00.spx')],
  runs: [],
}

describe('reader media', () => {
  it('distinguishes repeated pronunciations within each region', () => {
    expect(recordingLabels(section)).toEqual(['UK', 'US', 'UK 2', 'US 2'])
    expect(recordingLabels({ name: 'OALD9', audio: [
      media('media/english/uk_pron/a/app/apple/apple__gb_1.mp3'),
      media('media/english/us_pron/a/app/apple/apple__us_1.mp3'),
      media('fruit__gb_2.mp3'),
    ] })).toEqual(['UK', 'US', 'UK 2'])
  })

  it('uses a publisher label or a neutral fallback for unknown recording names', () => {
    expect(recordingLabels({ name: 'Sound', audio: [media('apple.spx')] })).toEqual(['Play'])
    expect(recordingLabels({ name: 'Sound', audio: [
      media('ukulele.spx', 'Slow'), media('apple.spx', ' '), media('apple_Uk.spx'),
    ] })).toEqual(['Slow', 'Clip 2', 'UK'])
  })

  it('encodes special characters in dictionary names and media paths', () => {
    expect(resourceURL({ ...section, name: 'Book A' }, media('sound/a #1?.mp3')))
      .toBe('/res/Book%20A/sound/a%20%231%3F.mp3')
  })

  it('omits empty headings and audio controls from copied definitions', () => {
    expect(plainText([section])).toBe('')
    expect(plainText([section, {
      ...section, name: 'Book', runs: [{ text: 'word', italic: false, bold: false, link: null }],
    }])).toBe('Book\nword')
  })
})
