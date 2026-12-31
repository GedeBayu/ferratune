import type { ScenarioProfileId, TabId } from '../types';

export type ParsedCommand =
  | { type: 'profile'; id: ScenarioProfileId; name: string }
  | { type: 'clean_ram' }
  | { type: 'check_update' }
  | { type: 'open_tab'; tab: TabId; name: string }
  | { type: 'score' }
  | { type: 'unknown' };

export function parseCommand(input: string): ParsedCommand {
  const t = input.trim().toLowerCase();
  if (t.includes('valorant') && (t.includes('mode') || t.includes('boost'))) {
    return { type: 'profile', id: 1, name: 'Mode Valorant' };
  }
  if (t.includes('kuliah') || t.includes('revit') || t.includes('sketchup')) {
    return { type: 'profile', id: 2, name: 'Mode Kuliah' };
  }
  if (t.includes('santai')) {
    return { type: 'profile', id: 3, name: 'Mode Santai' };
  }
  if (t.includes('ram') && (t.includes('bersih') || t.includes('clean'))) {
    return { type: 'clean_ram' };
  }
  if (t.includes('pembaruan') || t.includes('update')) {
    return { type: 'check_update' };
  }
  if (t.includes('skor') || t.includes('kesehatan')) {
    return { type: 'score' };
  }
  if (t.includes('cleaner')) {
    return { type: 'open_tab', tab: 1, name: 'Cleaner' };
  }
  if (t.includes('startup')) {
    return { type: 'open_tab', tab: 2, name: 'Startup' };
  }
  if (t.includes('boost')) {
    return { type: 'open_tab', tab: 3, name: 'Valorant Boost' };
  }
  if (t.includes('renaccel') || t.includes('mouse')) {
    return { type: 'open_tab', tab: 4, name: 'RenAccel' };
  }
  if (t.includes('soundboard') || t.includes('sfx')) {
    return { type: 'open_tab', tab: 8, name: 'Soundboard' };
  }
  if (t.includes('voice') || t.includes('suara')) {
    return { type: 'open_tab', tab: 5, name: 'VoiceMixer' };
  }
  if (t.includes('keyboard') || t.includes('tombol')) {
    return { type: 'open_tab', tab: 6, name: 'KeyRemapper' };
  }
  if (t.includes('pengaturan') || t.includes('setting')) {
    return { type: 'open_tab', tab: 7, name: 'Pengaturan' };
  }
  if (t.includes('dashboard')) {
    return { type: 'open_tab', tab: 0, name: 'Dashboard' };
  }
  return { type: 'unknown' };
}
