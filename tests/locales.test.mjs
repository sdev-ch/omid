import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {catalogs} from '../src/locales.mjs';
test('all three languages cover the same keys and do not mix Arabic and Latin UI',()=>{
 const keys=Object.keys(catalogs.en).sort(),html=readFileSync(new URL('../index.html',import.meta.url),'utf8');
 for(const [lang,cat] of Object.entries(catalogs)){
  assert.deepEqual(Object.keys(cat).sort(),keys);
  for(const [key,value] of Object.entries(cat)){
   assert.ok(value.trim(),key);assert.equal(/[\u0600-\u06ff]/.test(value),lang==='ar',lang+': '+key);
  }
  for(const m of html.matchAll(/data-(?:i|placeholder|aria|title)="([^"]+)"/g))assert.ok(Object.hasOwn(cat,m[1]),lang+': '+m[1]);
 }
});
