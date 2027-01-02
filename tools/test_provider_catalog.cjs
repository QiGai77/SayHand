// Render the real embedded settings page with an isolated WebView host fixture.
// No user account, real credentials, model API or external network request.
const {chromium} = require('playwright');
const fs = require('fs');
const assert = require('node:assert/strict');
const path = require('node:path');
const os = require('node:os');
const {pathToFileURL}=require('node:url');
const root=path.resolve(__dirname,'..');
const out=process.env.SAYHAND_UI_TEST_OUT||fs.mkdtempSync(path.join(os.tmpdir(),'sayhand-provider-ui-'));
fs.mkdirSync(out,{recursive:true});
const fixtureHTML=path.join(out,'settings-fixture.html');
const transparent='data:image/gif;base64,R0lGODlhAQABAAD/ACwAAAAAAQABAAACADs=';
fs.writeFileSync(fixtureHTML,fs.readFileSync(root+'/assets/settings.html','utf8').replace(/\{\{(ball|light|pen)\}\}/g,transparent));
const presets=JSON.parse(fs.readFileSync(root+'/defaults/provider-presets.json','utf8'));
const base={catalog_layout:'list',lang:'zh',work:'api',hear:'api',first:false,page:'work',acc:{api:{tail:'0000'},deepseek:null,plan:null},services:[],service:{work:'',hear:''},rows:[
{id:'speed',name:'speed',value:'fast',why:'',options:[['normal','normal'],['fast','quick']]},
{id:'pointer',name:'pointer',value:'fast',options:[['slow','slow'],['fast','fast']]},
{id:'ear',name:'ear',value:'letters',options:[['live','live'],['letters','letters']]},
{id:'speed-deepseek',name:'speed',value:'fast',options:[['normal','normal'],['fast','quick']]},
{id:'speed-custom',name:'speed',value:'normal',options:[['normal','normal'],['fast','quick']]}],
talk:{mode:'key',name:'F8',key:'f8',mic:'',mics:['Fixture']},prefs:{lines:[],most:3000,log:false},workflows:[],version:{now:'0.4.0',newer:''},provider_presets:presets};
(async()=>{
 const browser=await chromium.launch({timeout:20000,headless:true,...(process.env.SAYHAND_TEST_BROWSER?{executablePath:process.env.SAYHAND_TEST_BROWSER}:process.platform==='win32'?{channel:'msedge'}:{}),args:['--no-sandbox','--disable-dev-shm-usage']});
 const page=await browser.newPage({viewport:{width:440,height:672},reducedMotion:'reduce'});
 page.setDefaultTimeout(12000);
 let errors=[],requests=[];
 page.on('pageerror',e=>{errors.push(e.message);console.error('pageerror:',e.message)});page.on('console',m=>{if(m.type()==='error'){errors.push(m.text());console.error('console:',m.text())}});
 await page.route('http**',r=>{requests.push(r.request().url());return r.abort();});
 await page.addInitScript(({fixture})=>{
   const messages=[],handlers=[];
   window.fixtureMessages=messages;
   window.testSend=m=>handlers.forEach(f=>f({data:m}));
   const emit=m=>setTimeout(()=>window.testSend(m),15);
   const c=window.chrome||{};
   if(!window.chrome) Object.defineProperty(window,'chrome',{value:c});
   Object.defineProperty(c,'webview',{value:{addEventListener:(t,f)=>{if(t==='message')handlers.push(f)},postMessage:m=>{
     messages.push(JSON.parse(JSON.stringify(m)));
     if(m.do==='catalog-layout')fixture.catalog_layout=m.value;
     if(m.do==='ready')emit({say:'state',state:fixture});
     if(m.do==='models')emit({say:'models',n:m.n,names:m.url.includes(':3425/')?[['group/fast',''],['openai/gpt-vision','']]:[['fixture-vision-a',''],['fixture-vision-b','']]});
     if(m.do==='test'&&!window.deferTest)emit({say:'tested',n:m.n,ok:true,text:'模拟测试通过（仅测试 UI 桥接）',bad:''});
     if(m.do==='use'){
       const item={id:m.url.includes(':3425/')?'fixture-magpie':'fixture-local',name:m.name,url:m.url,host:new URL(m.url).host,key:!!m.key,tail:'',work:m.model,hear:'',full:{work:'',hear:''},after:{work:null,hear:null}};
       fixture.services=[item];fixture.work='custom';fixture.service.work=item.id;
       emit({say:'connected',side:m.side,who:'custom',id:item.id,state:fixture});
     }
   }}});
 },{fixture:base});
 await page.goto(pathToFileURL(fixtureHTML).href,{waitUntil:'domcontentloaded'});
 await page.locator('#tab-custom').click(); await page.locator('#add').click();
 await page.locator('#provider-list').waitFor();
 assert.equal(await page.locator('#catalog-layout-list').getAttribute('aria-pressed'),'true');
 assert.equal(await page.locator('.provider-list-row').count(),presets.length);
 await page.waitForFunction(()=>Array.from(document.querySelectorAll('.provider-list-row img')).every(img=>img.complete && img.naturalWidth>0));
 await page.screenshot({path:path.join(out,'sayhand-catalog-list.png')});
 await page.locator('#filter-local').click();assert.equal(await page.locator('.provider-list-row').count(),5);
 await page.locator('#provider-search').fill('Magpie');assert.equal(await page.locator('.provider-list-row').count(),1);
 await page.screenshot({path:path.join(out,'sayhand-catalog-list-local.png')});
 await page.locator('#catalog-layout-honeycomb').click();
 assert.equal(await page.locator('.provider-list-row').count(),0);
 assert.equal(await page.locator('.provider-tile').count(),1);
 assert.equal(await page.locator('#provider-search').inputValue(),'Magpie');
 assert.equal(await page.locator('#filter-local').getAttribute('aria-pressed'),'true');
 assert.equal(await page.locator('#catalog-layout-honeycomb').getAttribute('aria-pressed'),'true');
 let layoutMessages=await page.evaluate(()=>window.fixtureMessages);
 assert(layoutMessages.some(x=>x.do==='catalog-layout'&&x.value==='honeycomb'));
 assert(!layoutMessages.some(x=>['models','test','use'].includes(x.do)));
 await page.locator('#back').click();await page.locator('#add').click();
 assert.equal(await page.locator('#catalog-layout-honeycomb').getAttribute('aria-pressed'),'true');

 assert.equal(await page.locator('.provider-tile').count(),presets.length);
 assert.equal(await page.locator('.provider-tile .provider-mark img').count(),presets.length);
 await page.waitForFunction(()=>Array.from(document.querySelectorAll('.provider-tile .provider-mark img')).every(img=>img.complete && img.naturalWidth>0 && img.src.startsWith('data:image/svg+xml;base64,')));
 assert.equal(await page.locator('.provider-tile .provider-mark').evaluateAll(nodes=>nodes.filter(n=>n.textContent.trim()).length),0);
 const rowLengths=await page.locator('.honey-row').evaluateAll(rows=>rows.map(r=>r.children.length));
 assert.deepEqual(rowLengths.slice(0,4),[3,2,3,2]);
 const initial=await page.locator('.honey-row').evaluateAll(rows=>rows.slice(0,2).map(r=>r.firstElementChild.getBoundingClientRect().x));
 assert(initial[1]>initial[0]+20,'staggered rows');
 assert.equal(await page.locator('#preset-openai').getAttribute('aria-label'),'OpenAI API — Responses');
 assert.equal(await page.locator('.honey-entry').first().evaluate(n=>getComputedStyle(n).animationName),'none','reduced motion');
 await page.screenshot({path:path.join(out,'sayhand-catalog-zh.png')});
 // Verify proximity animation with motion enabled, including neighboring lens
 // response and stability of actual hit rectangles.
 await page.emulateMedia({reducedMotion:'no-preference'});
 await page.waitForTimeout(650);
 const beforeBounds=await page.locator('#preset-claude').boundingBox();
 await page.locator('#preset-claude .glass-lens').hover();
 await page.waitForFunction(()=>parseFloat(document.querySelector('#preset-claude').style.getPropertyValue('--lens-scale'))>1.14);
 assert(await page.locator('#preset-openai').evaluate(n=>parseFloat(n.style.getPropertyValue('--lens-scale'))>1));
 assert.deepEqual(await page.locator('#preset-claude').boundingBox(),beforeBounds);
 await page.waitForTimeout(300);
 await page.screenshot({path:path.join(out,'sayhand-catalog-hover.png')});
 if(process.env.SAYHAND_MOTION_CAPTURE){
   const motion=path.join(out,'motion');fs.mkdirSync(motion,{recursive:true});
   let seq=0;const frame=async()=>{await page.screenshot({path:path.join(motion,String(seq++).padStart(3,'0')+'.png')});};
   await page.mouse.move(4,4);await page.waitForTimeout(300);await frame();
   for(const id of ['openai','claude','gemini','grok','deepseek','kimi']){
     const b=await page.locator('#preset-'+id+' .glass-lens').boundingBox();
     await page.mouse.move(b.x+b.width/2,b.y+b.height/2);
     await page.waitForTimeout(80);await frame();await page.waitForTimeout(140);await frame();
   }
   await page.mouse.move(4,4);await page.waitForTimeout(230);await frame();
   await page.locator('#filter-local').click();
   for(let i=0;i<5;i++){await page.waitForTimeout(85);await frame();}
   await page.locator('#filter-all').click();await page.waitForTimeout(650);
 }

 await page.mouse.move(4,4);
 await page.waitForFunction(()=>!document.querySelector('#preset-claude').style.getPropertyValue('--lens-scale'));
 await page.emulateMedia({reducedMotion:'reduce'});
 const footer=await page.locator('#custom-endpoint').boundingBox();assert(footer.y+footer.height<=672);
 await page.locator('#filter-local').click();assert.equal(await page.locator('.provider-tile').count(),5);
 await page.screenshot({path:path.join(out,'sayhand-catalog-local.png')});
 // Every tile remains a real accessible button; clipped corners may overlap but centers never do.
 assert(await page.locator('.provider-tile').evaluateAll(nodes=>nodes.every(n=>{const r=n.getBoundingClientRect();return document.elementFromPoint(r.x+r.width/2,r.y+r.height/2)?.closest('button')===n;})));
 await page.locator('#filter-local').focus();await page.keyboard.press('Tab');assert.equal(await page.evaluate(()=>document.activeElement.id),'preset-magpie');
 assert.equal(await page.locator('#preset-magpie .glass-lens').evaluate(n=>getComputedStyle(n).outlineColor),'rgb(47, 86, 140)');
 await page.locator('#provider-search').focus();
 await page.locator('#provider-search').fill('zzzz-no-provider');assert.equal(await page.locator('.provider-tile').count(),0);
 await page.getByText('没有匹配的渠道，试试其他关键词。').waitFor();
 await page.locator('#provider-search').fill('LM Studio');assert.equal(await page.locator('.provider-tile').count(),1);
 await page.locator('#preset-lmstudio').click();await page.locator('#c-url').waitFor();
 assert.equal(await page.locator('#c-url').inputValue(),'http://127.0.0.1:1234/v1/chat/completions');
 assert.equal(await page.locator('#c-key').inputValue(),'');
 let m=await page.evaluate(()=>window.fixtureMessages);assert.equal(m.filter(x=>['models','test','use'].includes(x.do)).length,0);
 await page.locator('.provider-banner .provider-mark img').waitFor();
 await page.screenshot({path:path.join(out,'sayhand-provider-setup.png')});
 await page.locator('#fetch-models').click();await page.getByText('获取到 2 个模型').waitFor();
 await page.locator('#c-model').click();await page.getByText('fixture-vision-b',{exact:true}).click();
 assert.equal(await page.locator('#c-model').inputValue(),'fixture-vision-b');
 await page.locator('#try').click();await page.getByRole('button',{name:'使用',exact:true}).waitFor();await page.getByRole('button',{name:'使用',exact:true}).click();
 await page.locator('#s-fixture-local').waitFor();assert.equal(await page.locator('#s-fixture-local').getAttribute('aria-pressed'),'true');
 m=await page.evaluate(()=>window.fixtureMessages);
 assert(m.some(x=>x.do==='test'&&x.model==='fixture-vision-b'&&x.url==='http://127.0.0.1:1234/v1/chat/completions'));
 assert(m.some(x=>x.do==='use'&&x.model==='fixture-vision-b'));
 await page.locator('#s-fixture-local .provider-mark img').waitFor();
 await page.screenshot({path:path.join(out,'sayhand-provider-connected.png')});
 // The Magpie template uses the actual documented loopback chat endpoint.
 // Simulated list provides a routing group whose full ID must survive test/use.
 await page.locator('#add').click();await page.locator('#filter-local').click();
 await page.locator('#preset-magpie').click();await page.locator('#c-url').waitFor();
 assert.equal(await page.locator('#c-url').inputValue(),'http://127.0.0.1:3425/v1/chat/completions');
 assert.equal(await page.locator('#c-key').inputValue(),'');
 await page.screenshot({path:path.join(out,'sayhand-provider-magpie.png')});
 await page.locator('#fetch-models').click();await page.getByText('获取到 2 个模型').waitFor();
 await page.locator('#c-model').click();await page.getByRole('option').filter({hasText:'group/fast'}).click();
 assert.equal(await page.locator('#c-model').inputValue(),'group/fast');
 await page.locator('#try').click();await page.getByRole('button',{name:'使用',exact:true}).waitFor();await page.getByRole('button',{name:'使用',exact:true}).click();
 await page.locator('#s-fixture-magpie').waitFor();
 m=await page.evaluate(()=>window.fixtureMessages);
 assert(m.some(x=>x.do==='models'&&x.url==='http://127.0.0.1:3425/v1/chat/completions'&&x.key===''));
 assert(m.some(x=>x.do==='use'&&x.model==='group/fast'&&x.key===''));

 await page.locator('#add').click();await page.locator('#provider-search').fill('OpenRouter');await page.locator('#preset-openrouter').click();await page.locator('#c-key').fill('synthetic-secret-for-test');
 await page.locator('#preset-doc').click();await page.locator('#preset-key').click();m=await page.evaluate(()=>window.fixtureMessages);
 assert(m.some(x=>x.do==='open'&&x.what==='preset-doc:openrouter'));
 assert(m.some(x=>x.do==='open'&&x.what==='preset-key:openrouter'));
 await page.locator('#c-url').fill('https://another.example/v1/chat/completions');
 assert.equal(await page.locator('#c-key').inputValue(),'');
 assert(!await page.locator('.provider-banner').isVisible());
 assert(!await page.locator('#preset-key').isVisible());
 await page.locator('#c-model').fill('fixture-id');
 await page.evaluate(()=>window.deferTest=true);
 await page.locator('#try').click();
 await page.locator('#stop').click();
 await page.locator('#try').click();
 const [stale,current]=await page.evaluate(()=>window.fixtureMessages.filter(x=>x.do==='test').slice(-2));
 assert(stale.n && current.n && stale.n!==current.n);
 await page.evaluate(n=>window.testSend({say:'tested',n,ok:true,text:'old'}),stale.n);
 assert(await page.locator('#stop').isVisible(),'stale result must not enable Use');
 await page.evaluate(n=>window.testSend({say:'tested',n,ok:true,text:'current'}),current.n);
 await page.getByRole('button',{name:'使用',exact:true}).waitFor();
 await page.evaluate(n=>window.testSend({say:'tested',n,ok:false,save:true,text:'fixture save error'}),current.n);
 await page.getByText('fixture save error').waitFor();
 m=await page.evaluate(()=>window.fixtureMessages);
 assert(!m.some(x=>x.url?.includes('another.example')&&x.key==='synthetic-secret-for-test'));
 await page.locator('#back').click();await page.locator('#back').click();
 // Hearing catalog has only entries with a documented speech endpoint.
 await page.evaluate(()=>window.testSend({say:'go',page:'hear'}));await page.locator('#tab-custom').click();await page.locator('#add').click();
 assert.equal(await page.locator('.provider-tile').count(),presets.filter(p=>p.hear).length);
 assert.equal(await page.locator('#preset-claude').count(),0);
 await page.screenshot({path:path.join(out,'sayhand-catalog-hear.png')});
 await page.locator('#custom-endpoint').click();assert.equal(await page.locator('#c-url').inputValue(),'');
 assert.equal(await page.locator('#c-key').inputValue(),'');
 // English and the smaller window keep the catalog footer and manual path visible.
 await page.setViewportSize({width:360,height:672});
 await page.evaluate(f=>{f.lang='en';window.testSend({say:'state',state:f});window.testSend({say:'go',page:'work'});},base);
 await page.locator('#tab-custom').click();await page.locator('#add').click();
 await page.getByRole('heading',{name:'Model providers'}).waitFor();
 await page.locator('#catalog-layout-list').click();
 assert.equal(await page.locator('.provider-list-row').count(),presets.length);
 await page.screenshot({path:path.join(out,'sayhand-catalog-list-en.png')});
 await page.locator('#catalog-layout-honeycomb').click();
 const smallFooter=await page.locator('#custom-endpoint').boundingBox();assert(smallFooter.y+smallFooter.height<=672 && smallFooter.x+smallFooter.width<=360);
 await page.screenshot({path:path.join(out,'sayhand-catalog-en-narrow.png')});
 await page.emulateMedia({reducedMotion:'no-preference'});
 await page.locator('#filter-gateway').click();
 assert.equal(await page.locator('.honey-entry').first().evaluate(n=>getComputedStyle(n).animationName),'honey-arrive');
 await page.locator('#filter-all').click();
 const visibleWidth=await page.locator('.provider-grid').evaluate(n=>n.scrollWidth<=n.clientWidth+1);
 assert(visibleWidth,'no horizontal scroll at narrow width');
 assert.deepEqual(errors,[]);assert.deepEqual(requests,[]);
 console.log(JSON.stringify({status:'PASS',templates:presets.length,speech:presets.filter(p=>p.hear).length,network_requests:requests.length,page_errors:errors,artifacts:out,tests:['offline brand SVGs','list and honeycomb toggle with preserved filters','layout preference on re-entry','staggered glass honeycomb','pointer proximity and stable targets','Magpie route ID selection','focus and hit targets','reduced motion','role catalog','filter','search','prefill','explicit fetch','model selection','test/use bridge','key and branding origin checks','stale probe rejection','save error feedback','allowlisted docs','footer within view']}));
 await browser.close();
})().catch(e=>{console.error(e);process.exit(1)});
