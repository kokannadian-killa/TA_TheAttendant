/**
 * The Attendant: Sovereign Edition (BASE)
 * Copyright (c) 2026 Kaine Mathew Couture
 * All rights reserved.
 *
 * Sovereign AI Technologies Inc. is a planned business name.
 * All intellectual property rights are currently held by the author.
 * Upon formal incorporation, rights will be assigned to the corporate entity.
 *
 * This file is part of the open core of BASE and is licensed under the MIT License.
 * See LICENSE in the project root for full terms.
 */

(function(){const e=document.createElement("link").relList;if(e&&e.supports&&e.supports("modulepreload"))return;for(const o of document.querySelectorAll('link[rel="modulepreload"]'))i(o);new MutationObserver(o=>{for(const r of o)if(r.type==="childList")for(const a of r.addedNodes)a.tagName==="LINK"&&a.rel==="modulepreload"&&i(a)}).observe(document,{childList:!0,subtree:!0});function n(o){const r={};return o.integrity&&(r.integrity=o.integrity),o.referrerPolicy&&(r.referrerPolicy=o.referrerPolicy),o.crossOrigin==="use-credentials"?r.credentials="include":o.crossOrigin==="anonymous"?r.credentials="omit":r.credentials="same-origin",r}function i(o){if(o.ep)return;o.ep=!0;const r=n(o);fetch(o.href,r)}})();/*! Capacitor: https://capacitorjs.com/ - MIT License */const ne=t=>{const e=new Map;e.set("web",{name:"web"});const n=t.CapacitorPlatforms||{currentPlatform:{name:"web"},platforms:e},i=(r,a)=>{n.platforms.set(r,a)},o=r=>{n.platforms.has(r)&&(n.currentPlatform=n.platforms.get(r))};return n.addPlatform=i,n.setPlatform=o,n},re=t=>t.CapacitorPlatforms=ne(t),D=re(typeof globalThis<"u"?globalThis:typeof self<"u"?self:typeof window<"u"?window:typeof global<"u"?global:{});D.addPlatform;D.setPlatform;var L;(function(t){t.Unimplemented="UNIMPLEMENTED",t.Unavailable="UNAVAILABLE"})(L||(L={}));class U extends Error{constructor(e,n,i){super(e),this.message=e,this.code=n,this.data=i}}const oe=t=>{var e,n;return t!=null&&t.androidBridge?"android":!((n=(e=t==null?void 0:t.webkit)===null||e===void 0?void 0:e.messageHandlers)===null||n===void 0)&&n.bridge?"ios":"web"},ae=t=>{var e,n,i,o,r;const a=t.CapacitorCustomPlatform||null,s=t.Capacitor||{},l=s.Plugins=s.Plugins||{},c=t.CapacitorPlatforms,P=()=>a!==null?a.name:oe(t),m=((e=c==null?void 0:c.currentPlatform)===null||e===void 0?void 0:e.getPlatform)||P,k=()=>m()!=="web",S=((n=c==null?void 0:c.currentPlatform)===null||n===void 0?void 0:n.isNativePlatform)||k,N=d=>{const u=A.get(d);return!!(u!=null&&u.platforms.has(m())||R(d))},V=((i=c==null?void 0:c.currentPlatform)===null||i===void 0?void 0:i.isPluginAvailable)||N,K=d=>{var u;return(u=s.PluginHeaders)===null||u===void 0?void 0:u.find(x=>x.name===d)},R=((o=c==null?void 0:c.currentPlatform)===null||o===void 0?void 0:o.getPluginHeader)||K,J=d=>t.console.error(d),Q=(d,u,x)=>Promise.reject(`${x} does not have an implementation of "${u}".`),A=new Map,X=(d,u={})=>{const x=A.get(d);if(x)return console.warn(`Capacitor plugin "${d}" already registered. Cannot register plugins twice.`),x.proxy;const v=m(),E=R(d);let h;const Z=async()=>(!h&&v in u?h=typeof u[v]=="function"?h=await u[v]():h=u[v]:a!==null&&!h&&"web"in u&&(h=typeof u.web=="function"?h=await u.web():h=u.web),h),ee=(f,p)=>{var b,w;if(E){const y=E==null?void 0:E.methods.find(g=>p===g.name);if(y)return y.rtype==="promise"?g=>s.nativePromise(d,p.toString(),g):(g,T)=>s.nativeCallback(d,p.toString(),g,T);if(f)return(b=f[p])===null||b===void 0?void 0:b.bind(f)}else{if(f)return(w=f[p])===null||w===void 0?void 0:w.bind(f);throw new U(`"${d}" plugin is not implemented on ${v}`,L.Unimplemented)}},B=f=>{let p;const b=(...w)=>{const y=Z().then(g=>{const T=ee(g,f);if(T){const $=T(...w);return p=$==null?void 0:$.remove,$}else throw new U(`"${d}.${f}()" is not implemented on ${v}`,L.Unimplemented)});return f==="addListener"&&(y.remove=async()=>p()),y};return b.toString=()=>`${f.toString()}() { [capacitor code] }`,Object.defineProperty(b,"name",{value:f,writable:!1,configurable:!1}),b},j=B("addListener"),M=B("removeListener"),te=(f,p)=>{const b=j({eventName:f},p),w=async()=>{const g=await b;M({eventName:f,callbackId:g},p)},y=new Promise(g=>b.then(()=>g({remove:w})));return y.remove=async()=>{console.warn("Using addListener() without 'await' is deprecated."),await w()},y},I=new Proxy({},{get(f,p){switch(p){case"$$typeof":return;case"toJSON":return()=>({});case"addListener":return E?te:j;case"removeListener":return M;default:return B(p)}}});return l[d]=I,A.set(d,{name:d,proxy:I,platforms:new Set([...Object.keys(u),...E?[v]:[]])}),I},Y=((r=c==null?void 0:c.currentPlatform)===null||r===void 0?void 0:r.registerPlugin)||X;return s.convertFileSrc||(s.convertFileSrc=d=>d),s.getPlatform=m,s.handleError=J,s.isNativePlatform=S,s.isPluginAvailable=V,s.pluginMethodNoop=Q,s.registerPlugin=Y,s.Exception=U,s.DEBUG=!!s.DEBUG,s.isLoggingEnabled=!!s.isLoggingEnabled,s.platform=s.getPlatform(),s.isNative=s.isNativePlatform(),s},se=t=>t.Capacitor=ae(t),C=se(typeof globalThis<"u"?globalThis:typeof self<"u"?self:typeof window<"u"?window:typeof global<"u"?global:{}),O=C.registerPlugin;C.Plugins;class F{constructor(e){this.listeners={},this.windowListeners={},e&&(console.warn(`Capacitor WebPlugin "${e.name}" config object was deprecated in v3 and will be removed in v4.`),this.config=e)}addListener(e,n){this.listeners[e]||(this.listeners[e]=[]),this.listeners[e].push(n);const o=this.windowListeners[e];o&&!o.registered&&this.addWindowListener(o);const r=async()=>this.removeListener(e,n),a=Promise.resolve({remove:r});return Object.defineProperty(a,"remove",{value:async()=>{console.warn("Using addListener() without 'await' is deprecated."),await r()}}),a}async removeAllListeners(){this.listeners={};for(const e in this.windowListeners)this.removeWindowListener(this.windowListeners[e]);this.windowListeners={}}notifyListeners(e,n){const i=this.listeners[e];i&&i.forEach(o=>o(n))}hasListeners(e){return!!this.listeners[e].length}registerWindowListener(e,n){this.windowListeners[n]={registered:!1,windowEventName:e,pluginEventName:n,handler:i=>{this.notifyListeners(n,i)}}}unimplemented(e="not implemented"){return new C.Exception(e,L.Unimplemented)}unavailable(e="not available"){return new C.Exception(e,L.Unavailable)}async removeListener(e,n){const i=this.listeners[e];if(!i)return;const o=i.indexOf(n);this.listeners[e].splice(o,1),this.listeners[e].length||this.removeWindowListener(this.windowListeners[e])}addWindowListener(e){window.addEventListener(e.windowEventName,e.handler),e.registered=!0}removeWindowListener(e){e&&(window.removeEventListener(e.windowEventName,e.handler),e.registered=!1)}}const _=t=>encodeURIComponent(t).replace(/%(2[346B]|5E|60|7C)/g,decodeURIComponent).replace(/[()]/g,escape),W=t=>t.replace(/(%[\dA-F]{2})+/gi,decodeURIComponent);class ie extends F{async getCookies(){const e=document.cookie,n={};return e.split(";").forEach(i=>{if(i.length<=0)return;let[o,r]=i.replace(/=/,"CAP_COOKIE").split("CAP_COOKIE");o=W(o).trim(),r=W(r).trim(),n[o]=r}),n}async setCookie(e){try{const n=_(e.key),i=_(e.value),o=`; expires=${(e.expires||"").replace("expires=","")}`,r=(e.path||"/").replace("path=",""),a=e.url!=null&&e.url.length>0?`domain=${e.url}`:"";document.cookie=`${n}=${i||""}${o}; path=${r}; ${a};`}catch(n){return Promise.reject(n)}}async deleteCookie(e){try{document.cookie=`${e.key}=; Max-Age=0`}catch(n){return Promise.reject(n)}}async clearCookies(){try{const e=document.cookie.split(";")||[];for(const n of e)document.cookie=n.replace(/^ +/,"").replace(/=.*/,`=;expires=${new Date().toUTCString()};path=/`)}catch(e){return Promise.reject(e)}}async clearAllCookies(){try{await this.clearCookies()}catch(e){return Promise.reject(e)}}}O("CapacitorCookies",{web:()=>new ie});const le=async t=>new Promise((e,n)=>{const i=new FileReader;i.onload=()=>{const o=i.result;e(o.indexOf(",")>=0?o.split(",")[1]:o)},i.onerror=o=>n(o),i.readAsDataURL(t)}),ce=(t={})=>{const e=Object.keys(t);return Object.keys(t).map(o=>o.toLocaleLowerCase()).reduce((o,r,a)=>(o[r]=t[e[a]],o),{})},de=(t,e=!0)=>t?Object.entries(t).reduce((i,o)=>{const[r,a]=o;let s,l;return Array.isArray(a)?(l="",a.forEach(c=>{s=e?encodeURIComponent(c):c,l+=`${r}=${s}&`}),l.slice(0,-1)):(s=e?encodeURIComponent(a):a,l=`${r}=${s}`),`${i}&${l}`},"").substr(1):null,ue=(t,e={})=>{const n=Object.assign({method:t.method||"GET",headers:t.headers},e),o=ce(t.headers)["content-type"]||"";if(typeof t.data=="string")n.body=t.data;else if(o.includes("application/x-www-form-urlencoded")){const r=new URLSearchParams;for(const[a,s]of Object.entries(t.data||{}))r.set(a,s);n.body=r.toString()}else if(o.includes("multipart/form-data")||t.data instanceof FormData){const r=new FormData;if(t.data instanceof FormData)t.data.forEach((s,l)=>{r.append(l,s)});else for(const s of Object.keys(t.data))r.append(s,t.data[s]);n.body=r;const a=new Headers(n.headers);a.delete("content-type"),n.headers=a}else(o.includes("application/json")||typeof t.data=="object")&&(n.body=JSON.stringify(t.data));return n};class fe extends F{async request(e){const n=ue(e,e.webFetchExtra),i=de(e.params,e.shouldEncodeUrlParams),o=i?`${e.url}?${i}`:e.url,r=await fetch(o,n),a=r.headers.get("content-type")||"";let{responseType:s="text"}=r.ok?e:{};a.includes("application/json")&&(s="json");let l,c;switch(s){case"arraybuffer":case"blob":c=await r.blob(),l=await le(c);break;case"json":l=await r.json();break;case"document":case"text":default:l=await r.text()}const P={};return r.headers.forEach((m,k)=>{P[k]=m}),{data:l,headers:P,status:r.status,url:r.url}}async get(e){return this.request(Object.assign(Object.assign({},e),{method:"GET"}))}async post(e){return this.request(Object.assign(Object.assign({},e),{method:"POST"}))}async put(e){return this.request(Object.assign(Object.assign({},e),{method:"PUT"}))}async patch(e){return this.request(Object.assign(Object.assign({},e),{method:"PATCH"}))}async delete(e){return this.request(Object.assign(Object.assign({},e),{method:"DELETE"}))}}O("CapacitorHttp",{web:()=>new fe});const me="modulepreload",pe=function(t){return"/app/"+t},H={},ge=function(e,n,i){let o=Promise.resolve();if(n&&n.length>0){document.getElementsByTagName("link");const a=document.querySelector("meta[property=csp-nonce]"),s=(a==null?void 0:a.nonce)||(a==null?void 0:a.getAttribute("nonce"));o=Promise.allSettled(n.map(l=>{if(l=pe(l),l in H)return;H[l]=!0;const c=l.endsWith(".css"),P=c?'[rel="stylesheet"]':"";if(document.querySelector(`link[href="${l}"]${P}`))return;const m=document.createElement("link");if(m.rel=c?"stylesheet":me,c||(m.as="script"),m.crossOrigin="",m.href=l,s&&m.setAttribute("nonce",s),document.head.appendChild(m),c)return new Promise((k,S)=>{m.addEventListener("load",k),m.addEventListener("error",()=>S(new Error(`Unable to preload CSS for ${l}`)))})}))}function r(a){const s=new Event("vite:preloadError",{cancelable:!0});if(s.payload=a,window.dispatchEvent(s),!s.defaultPrevented)throw a}return o.then(a=>{for(const s of a||[])s.status==="rejected"&&r(s.reason);return e().catch(r)})},q=O("Geolocation",{web:()=>ge(()=>import("./web-CvvP_xx5.js"),[]).then(t=>new t.GeolocationWeb)}),G={render(){return`
      <div class="mobile-container">
        <div class="header">
          <span class="logo">🎩 T.A.</span>
          <span class="serverless">🔒 Local</span>
        </div>

        <div class="avatar-area">
          <canvas id="avatar-canvas" width="280" height="280"></canvas>
          <div class="status-badge">● Online</div>
          <div class="emotion-indicator" id="emotion">Listening...</div>
        </div>

        <div class="gamification-bar">
          <span class="streak">🔥 12 days</span>
          <span class="points">⭐ 1,240 BP</span>
        </div>

        <div class="chat-area">
          <div id="messages" class="messages"></div>
          <div class="input-row">
            <button id="red-btn" class="red-btn" title="Red Button Emergency">🚨</button>
            <button id="mic-btn" class="mic-btn">🎤</button>
            <input type="text" id="text-input" placeholder="Ask T.A. anything...">
            <button id="send-btn" class="send-btn">➤</button>
          </div>
        </div>
      </div>

      <style>
        .mobile-container {
          height: 100%;
          display: flex;
          flex-direction: column;
        }
        .header {
          display: flex;
          justify-content: space-between;
          align-items: center;
          padding: 12px 16px;
          background: #0d0d15;
          border-bottom: 1px solid #2a2a3a;
        }
        .logo { font-weight: 700; font-size: 1.1rem; }
        .serverless {
          background: rgba(0,255,136,0.1);
          color: #00ff88;
          padding: 4px 10px;
          border-radius: 12px;
          font-size: 0.7rem;
          border: 1px solid rgba(0,255,136,0.3);
        }
        .avatar-area {
          flex: 1;
          display: flex;
          flex-direction: column;
          align-items: center;
          justify-content: center;
          background: radial-gradient(circle at center, #1a1a2e 0%, #0a0a0f 100%);
          position: relative;
          padding: 1rem;
        }
        #avatar-canvas {
          border-radius: 50%;
          box-shadow: 0 0 40px rgba(100,100,200,0.3);
        }
        .status-badge {
          position: absolute;
          bottom: 60px;
          background: rgba(0,255,136,0.1);
          color: #00ff88;
          padding: 6px 16px;
          border-radius: 20px;
          font-size: 12px;
          border: 1px solid rgba(0,255,136,0.3);
        }
        .emotion-indicator {
          margin-top: 8px;
          font-size: 0.8rem;
          color: #8a8aaa;
        }
        .gamification-bar {
          display: flex;
          justify-content: center;
          gap: 1.5rem;
          padding: 8px;
          background: #12121a;
          border-top: 1px solid #2a2a3a;
          border-bottom: 1px solid #2a2a3a;
          font-size: 0.8rem;
        }
        .streak { color: #ff8844; }
        .points { color: #ffcc00; }
        .chat-area {
          height: 38%;
          background: #12121a;
          display: flex;
          flex-direction: column;
        }
        .messages {
          flex: 1;
          overflow-y: auto;
          padding: 12px;
        }
        .input-row {
          display: flex;
          padding: 10px;
          gap: 6px;
          border-top: 1px solid #2a2a3a;
        }
        .input-row input {
          flex: 1;
          background: #1a1a2e;
          border: 1px solid #2a2a3a;
          color: #e0e0e0;
          padding: 10px 14px;
          border-radius: 20px;
          font-size: 15px;
        }
        .mic-btn, .send-btn, .red-btn {
          width: 44px;
          height: 44px;
          border-radius: 50%;
          border: none;
          display: flex;
          align-items: center;
          justify-content: center;
          font-size: 18px;
        }
        .mic-btn { background: #3a3a5c; color: white; }
        .send-btn { background: #00ff88; color: #0a0a0f; }
        .red-btn { background: #ff4444; color: white; }
        .mic-btn:active, .send-btn:active, .red-btn:active {
          transform: scale(0.95);
        }
        .message {
          margin-bottom: 10px;
          padding: 10px 14px;
          border-radius: 14px;
          max-width: 80%;
          word-wrap: break-word;
          font-size: 0.9rem;
        }
        .message.user {
          background: #3a3a5c;
          margin-left: auto;
          border-bottom-right-radius: 4px;
        }
        .message.ta {
          background: #1a2a1a;
          border: 1px solid #2a3a2a;
          border-bottom-left-radius: 4px;
        }
      </style>
    `},init(t,e){this.platform=t,this.TaMobile=e,this.setupAvatar(),this.setupChat(),this.setupVoice(t),this.setupRedButton(),this.handleDeepLink()},handleDeepLink(){const e=new URLSearchParams(window.location.search).get("q");if(!e)return;const n=document.getElementById("text-input");n&&(n.value=e,window.history.replaceState({},"",window.location.pathname),setTimeout(()=>{var i;(i=document.getElementById("send-btn"))==null||i.click()},100))},setupAvatar(){const e=document.getElementById("avatar-canvas").getContext("2d");let n=0;const i=()=>{n+=.02;const o=Math.sin(n)*3;e.clearRect(0,0,280,280);const r=140,a=140+o,s=e.createRadialGradient(r,a,50,r,a,120);s.addColorStop(0,"rgba(100,100,200,0.15)"),s.addColorStop(1,"rgba(0,0,0,0)"),e.fillStyle=s,e.fillRect(0,0,280,280),e.fillStyle="#e8c4a0",e.beginPath(),e.ellipse(r,a,70,90,0,0,Math.PI*2),e.fill(),e.fillStyle="#2a1a0a",e.beginPath(),e.ellipse(r-22,a-18,7,9,0,0,Math.PI*2),e.ellipse(r+22,a-18,7,9,0,0,Math.PI*2),e.fill(),e.fillStyle="#fff",e.beginPath(),e.arc(r-19,a-21,3,0,Math.PI*2),e.arc(r+25,a-21,3,0,Math.PI*2),e.fill(),e.fillStyle="#5a3a2a",e.beginPath(),e.ellipse(r,a+32,18,4,0,0,Math.PI*2),e.fill(),requestAnimationFrame(i)};i()},setupChat(){const t=document.getElementById("text-input"),e=document.getElementById("send-btn"),n=document.getElementById("messages"),i=this.TaMobile,o=(a,s)=>{const l=document.createElement("div");l.className="message "+s,l.textContent=a,n.appendChild(l),n.scrollTop=n.scrollHeight},r=async()=>{const a=t.value.trim();if(a){o(a,"user"),t.value="",document.getElementById("emotion").textContent="Thinking...";try{const{text:s}=await i.textQuery({text:a});o(s,"ta"),document.getElementById("emotion").textContent="Listening..."}catch(s){o(`Error: ${s.message||s}`,"ta"),document.getElementById("emotion").textContent="Error"}}};e.addEventListener("click",r),t.addEventListener("keypress",a=>{a.key==="Enter"&&r()})},setupVoice(t){document.getElementById("mic-btn").addEventListener("click",async()=>{if(t==="web"){const n=new(window.SpeechRecognition||window.webkitSpeechRecognition);n.lang="en-US",n.start(),n.onresult=i=>{document.getElementById("text-input").value=i.results[0][0].transcript}}else console.log("Native voice → whisper.cpp on Estate")})},async getRedButtonLocation(){if(this.platform!=="web")try{await q.requestPermissions();const t=await q.getCurrentPosition({enableHighAccuracy:!0,timeout:5e3});return{lat:t.coords.latitude,lng:t.coords.longitude}}catch(t){return console.warn("Native geolocation unavailable:",t),{lat:null,lng:null}}if(!navigator.geolocation)return{lat:null,lng:null};try{const t=await new Promise((e,n)=>navigator.geolocation.getCurrentPosition(e,n,{timeout:5e3}));return{lat:t.coords.latitude,lng:t.coords.longitude}}catch(t){return console.warn("Geolocation unavailable:",t),{lat:null,lng:null}}},setupRedButton(){const t=document.getElementById("red-btn"),e=this.TaMobile;t.addEventListener("click",async()=>{if(!confirm(`🚨 ACTIVATE RED BUTTON?
This will alert all family members immediately.`))return;const{lat:n,lng:i}=await this.getRedButtonLocation(),o=n!=null?`Location: ${n.toFixed(4)}, ${i.toFixed(4)}`:"Location unavailable";try{const{text:r}=await e.redButton({lat:n??0,lng:i??0});alert(`${r}
${o}
(mesh mock relay)`)}catch(r){alert(`Red Button error: ${r.message||r}`)}})}},be="/ws";function he(){return typeof window>"u"?!1:window.location.pathname.startsWith("/app")}function we(){return`${window.location.protocol==="https:"?"wss:":"ws:"}//${window.location.host}${be}`}function ye(t){if(t.error)throw new Error(t.error);return t.type==="full"||t.type==="brief"?t.text||"(no reply text)":t.type==="urgent"?`${t.title||"Alert"}: ${t.body||""}`:t.type==="ack"?"Acknowledged.":JSON.stringify(t)}function ve(t){return new Promise((e,n)=>{const i=new WebSocket(we()),o=setTimeout(()=>{i.close(),n(new Error("Estate hub timed out"))},3e4);i.onopen=()=>{i.send(JSON.stringify({type:"text",text:t,user_id:"mobile-pwa"}))},i.onmessage=r=>{clearTimeout(o);try{const a=JSON.parse(r.data);e({text:ye(a)})}catch(a){n(a)}finally{i.close()}},i.onerror=()=>{clearTimeout(o),n(new Error("Could not reach Estate hub WebSocket"))}})}const Pe={async textQuery({text:t}){return he()?ve(t):{text:`(Spark) I heard you say: "${t}". Running locally with mock inference.`}},async redButton({lat:t,lng:e}){return{text:`🚨 RED BUTTON ACTIVATED by Explorer:${t!=null&&e!=null?` Location: ${Number(t).toFixed(4)}, ${Number(e).toFixed(4)}.`:""} Emergency alert sent to all family members.`,meshMock:!0}}},xe=O("TaMobile",{web:Pe}),z=C.getPlatform();console.log("T.A. running on:",z);document.getElementById("app").innerHTML=G.render();G.init(z,xe);export{F as W};
