const fs=require('node:fs'),path=require('node:path'),os=require('node:os'),assert=require('node:assert/strict');
const {chromium}=require('playwright'); const {pathToFileURL}=require('node:url');
const root=path.resolve(__dirname,'..'), tmp=fs.mkdtempSync(path.join(os.tmpdir(),'sayhand-benchmark-'));
const out=process.env.SAYHAND_BENCH_UI_OUT||tmp;fs.mkdirSync(out,{recursive:true});
const html=path.join(tmp,'settings.html'), transparent='data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+a3ioAAAAASUVORK5CYII=';
fs.writeFileSync(html,fs.readFileSync(path.join(root,'assets/settings.html'),'utf8').replace(/\{\{(ball|light|pen)\}\}/g,transparent));
const state={advanced:{look_back_s:{value:2,usual:2,min:0,max:10,step:1},look_back_per_s:{value:2,usual:2,min:1,max:10,step:1},look_back_memory:{least:1,most:2,limit:30},look:{value:'neon',usual:'neon',options:['neon','classic']},trail:{value:'on',usual:'on'}},catalog_layout:'list',lang:'zh',work:'api',hear:'api',first:false,page:'work',acc:{api:{tail:'0000'},deepseek:null,plan:null},services:[],service:{work:'',hear:''},rows:[],talk:{mode:'key',name:'F8',key:'f8',mic:'',mics:['Fixture']},prefs:{lines:[],most:3000,log:false},workflows:[],version:{now:'0.5.0',newer:''},provider_presets:[]};
const cases=Array.from({length:15},(_,i)=>({id:i+1,level:Math.min(5,Math.ceil((i+1)/2)),app:['Notepad','Windows','Excel','Excel','PowerPoint','Blender','Blender','KiCad','Blender','KiCad','Excel','Excel','Excel','Excel','Excel'][i],prompt:'Fixture prompt '+(i+1),check:'Independent checklist '+(i+1)}));
(async()=>{
 const browser=await chromium.launch({headless:true,...(process.env.SAYHAND_TEST_BROWSER?{executablePath:process.env.SAYHAND_TEST_BROWSER}:process.platform==='win32'?{channel:'msedge'}:{}),args:['--no-sandbox','--disable-dev-shm-usage']});
 try {const page=await browser.newPage({viewport:{width:920,height:460}});const errors=[],network=[];page.on('pageerror',e=>errors.push(e.message));await page.route('http**',r=>{network.push(r.request().url());return r.abort()});
 await page.addInitScript(({state,cases})=>{
  const listeners=[];let runs=[],suite=null;window.msg=[];const emit=m=>listeners.forEach(f=>f({data:m}));const report=()=>emit({say:'benchmark',data:{cases,runs,suite}});
  const mkRun=(id,index=0)=>({index,case:id,status:'running',model:'fixture',speed:'fast',elapsed_ms:7200,metrics:{requests:2,steps:3,first_response_ms:250,response_p90_ms:500,step_p90_ms:300},requests:[{id:7,status:'answered',first_action_ms:200,total_ms:500}],steps:[{id:1,action:'click',status:'done',finished_ms:400,dispatched_ms:200,screen_wait_ms:80}],verdict:null});
  const complete=r=>{r.status='claimed_done';r.total_ms=8100;r.elapsed_ms=8100;};
  window.finishFixture=()=>{complete(runs[0]);report();};
  window.suiteNext=()=>{
    complete(runs[0]);runs[0].assessment={status:'pass',passed:3,failed:0,unverified:0,total:3,checks:[{label:'平方表已保存',result:'pass',detail:'真实文件检查示例'}]};
    suite.completed=1;suite.auto_pass=1;suite.score={passed:3,failed:0,unverified:8,total:11};Object.assign(suite.entries[0],{status:'claimed_done',assessment:runs[0].assessment,total_ms:8100});Object.assign(suite.entries[1],{status:'running',run_id:1});suite.current_case=2;runs.push(mkRun(2,1));report();
  };
  const c=window.chrome||{};if(!window.chrome)Object.defineProperty(window,'chrome',{value:c});Object.defineProperty(c,'webview',{value:{addEventListener:(t,f)=>{if(t==='message')listeners.push(f)},postMessage:m=>{
    window.msg.push(m);
    if(m.do==='ready')setTimeout(()=>emit({say:'state',state}),10);
    if(m.do==='benchmark-start'){runs=[mkRun(m.id)];suite=null;}
    if(m.do==='benchmark-suite-start'){runs=[mkRun(1)];suite={status:'running',scope:m.scope,total:3,completed:0,current_case:1,elapsed_ms:7200,auto_pass:0,auto_fail:0,auto_pending:0,score:{passed:0,failed:0,unverified:11,total:11},entries:[{case:1,status:'running',run_id:0,limit_ms:120000},{case:2,status:'pending',limit_ms:120000},{case:3,status:'pending',limit_ms:180000}],artifact_dir:'fixture-only'};}
    if(m.do==='benchmark-stop'&&suite){suite.status='stopped';suite.reason='stopped';suite.current_case=null;for(const e of suite.entries){if(e.status==='running')e.status='stopped';else if(e.status==='pending')e.status='not_run';}runs.at(-1).status='stopped';}
    if(m.do==='benchmark-verdict')runs[m.index].verdict=m.pass;
    if(m.do.startsWith('benchmark-'))setTimeout(report,10);
    if(m.do==='benchmark-copy')setTimeout(()=>emit({say:'benchmark-copied'}),10);
  }}});},{state,cases});
 await page.bringToFront();await page.goto(pathToFileURL(html).href);await page.locator('#benchmark-open').click();await page.locator('#bench-case-10').waitFor();assert.equal(await page.locator('.bench-task').count(),15);await page.locator('#benchmark-excel').click();await page.waitForFunction(()=>document.querySelectorAll('.bench-task').length===7);await page.locator('#benchmark-all').click();await page.waitForFunction(()=>document.querySelectorAll('.bench-task').length===15);assert(await page.locator('#benchmark-pass').isDisabled());
 await page.locator('#bench-case-9').click();await page.locator('#benchmark-start').click();await page.waitForFunction(()=>document.querySelector('#benchmark-start').disabled);assert(await page.locator('#benchmark-stop').isEnabled());assert(await page.locator('#benchmark-pass').isDisabled());assert((await page.locator('#benchmark-timeline').innerText()).includes('click'));
 await page.screenshot({path:path.join(out,'operation-benchmark-running.png')});await page.evaluate(()=>window.finishFixture());await page.waitForFunction(()=>!document.querySelector('#benchmark-pass').disabled);assert((await page.locator('.bench-detail').innerText()).includes('待核验'));
 await page.locator('#benchmark-pass').click();await page.waitForFunction(()=>document.querySelector('.bench-detail').textContent.includes('人工验收：通过'));await page.locator('#benchmark-copy').click();await page.waitForFunction(()=>document.querySelector('#benchmark-copy').textContent.includes('已复制'));await page.screenshot({path:path.join(out,'operation-benchmark-passed.png')});
 await page.locator('#benchmark-standard').click();await page.waitForFunction(()=>document.querySelectorAll('button[id^="bench-case-"]').length===3);
 assert((await page.locator('#benchmark-suite-start').innerText()).includes('(3)'));
 await page.locator('#benchmark-suite-start').click();await page.locator('#benchmark-suite-progress').waitFor();
 assert(await page.locator('#benchmark-suite-start').isDisabled());assert(await page.locator('#benchmark-start').isDisabled());assert(await page.locator('#benchmark-stop').isEnabled());
 await page.evaluate(()=>window.suiteNext());await page.waitForFunction(()=>document.querySelector('#benchmark-suite-progress').textContent.includes('1/3'));
 await page.locator('#benchmark-suite-progress button').first().click();await page.locator('#benchmark-assessment').waitFor();
 assert((await page.locator('#benchmark-assessment').innerText()).includes('自动验收通过'));
 await page.screenshot({path:path.join(out,'operation-benchmark-auto-suite.png'),animations:'disabled'});
 await page.locator('#benchmark-stop').click();await page.waitForFunction(()=>!document.querySelector('#benchmark-suite-start').disabled);
 assert((await page.locator('#benchmark-suite-progress').innerText()).includes('未运行'));
 const messages=await page.evaluate(()=>window.msg);assert(messages.some(m=>m.do==='benchmark-suite-start'&&m.scope==='standard'));assert(messages.some(m=>m.do==='benchmark-stop'));assert(messages.some(m=>m.do==='benchmark-start'&&m.id===9));assert(messages.some(m=>m.do==='benchmark-verdict'&&m.pass===true));assert(messages.some(m=>m.do==='benchmark-copy'));assert.deepEqual(errors,[]);assert.deepEqual(network,[]);console.log('Benchmark UI: individual and standard suite selection, automatic queue progress and objective assessment, cancel, manual verification, JSON bridge and screenshots; no page errors or network. Synthetic bridge only.');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exit(1)});
