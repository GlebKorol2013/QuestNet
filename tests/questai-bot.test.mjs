import { strict as assert } from 'node:assert';
import { reply } from '../src/questai-bot.mjs';

assert.match(reply('Привет!'), /Привет/);
assert.match(reply('что ты умеешь'), /локальный бот/i);
assert.match(reply('какой сегодня курс валют'), /не знаю/i);
assert.match(reply('кто ты'), /заранее написанным правилам/i);
assert.match(reply('как открыть новую вкладку'), /Ctrl\+T/);
assert.match(reply('12 + 5'), /17/);
assert.match(reply('сколько будет 2,5 × 2?'), /5/);
assert.match(reply('10 / 0'), /ноль/);
assert.match(reply(''), /Напиши/);
assert.match(reply('сколько времени', { now: new Date('2026-01-01T12:34:00Z'), timeZone: 'UTC' }), /12:34/);
assert.match(reply('какая сегодня дата', { now: new Date('2026-01-01T12:34:00Z'), timeZone: 'UTC' }), /2026/);
console.log('QuestAI local bot: 11 tests passed');
