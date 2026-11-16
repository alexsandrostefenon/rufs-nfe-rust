let dataViewManager;
let loginResponse;
const listeners = [];
let aggregateChartOptions = {};
let aggregateChart = {};
const http_log = document.querySelector('#http-log');
const urlParams = new URLSearchParams(document.location.search);
const workingTimeout = urlParams.get("working_timeout") ? parseInt(urlParams.get("working_timeout")) : 100;
let activeWorkingProcess = null;
let lastClickHash = null;

function log(message) {
	if (workingTimeout > 100) {
		http_log.innerHTML = `<p>${new Date(Date.now()).toISOString()} ${message}</p>${http_log.innerHTML}`;

		if (http_log.hidden == true) {
			http_log.hidden = false;
		}
	}

	console.log(message);
}

function error(message) {
	if (workingTimeout > 100) {
		http_log.innerHTML = `<p style="color: red;">${message}</p>${http_log.innerHTML}`;

		if (http_log.hidden == true) {
			http_log.hidden = false;
		}
	}

	console.error(message);
}

function data_view_show(form_id) {
	const div_id = `div-${form_id}`;
	let data_view = document.getElementById(div_id);

	if (data_view != null) {
		if (data_view.hidden == true) {
			if (urlParams.get("debug") == "true")
				log(`${data_view.id}.hidden = false`);
			data_view.hidden = false;
		}
	} else {
		error(`Missing data_view ${div_id}`);
	}
}

function updateChanges(event, changes, changesReferences) {
	if (changes == null) {
		return;
	}

	if (changes instanceof Map) {
		changes = Object.fromEntries(changes);
	}

	if (urlParams.get("debug") == "true") {
		console.log(changes);
	}

	for (let [formId, fields] of Object.entries(changes)) {
		if (fields instanceof Map) {
			fields = Object.fromEntries(fields);
		}

		const instanceFormId = `${formId}`;
		const form = document.getElementById(instanceFormId);
		const divFormId = `div-${formId}`;
		const divForm = document.getElementById(divFormId);

		if (form == null) {
			error(`Missing form ${instanceFormId}`);
			continue;
		}

		if (divForm == null) {
			error(`Missing divForm ${divFormId}`);
			continue;
		}

		//data_view_show(formId);

		for (let [fieldName, value] of Object.entries(fields)) {
			/*
			if (form.hidden == true) {
				log(`${form.id}.hidden = false`);
				form.hidden = false;
			}
			*/
/*
			if (divForm.hidden == true) {
				log(`${divForm.id}.hidden = false`);
				divForm.hidden = false;
			}
*/
			if (Array.isArray(value)) {
				error(`Unexpected array fild (${fieldName})`);
			} else if (value != null && typeof value === 'object') {
				error(`Unexpected array fild (${fieldName})`);
			} else {
				const element = form.elements[fieldName];

				if (element == null) {
					log(`Missing element ${fieldName} in form ${form.name} !`);
					continue;
				}

				if (value == null || value == undefined) {
					element.value = "";
				} else {
					element.value = value;
				}

				for (let flagIndex = 0; flagIndex < 64; flagIndex++) {
					const elementFlag = form[`${fieldName}-${flagIndex}`];

					if (elementFlag == null) {
						break;
					}

					let flagValue = (value & (1 << flagIndex)) != 0;

					if (event.target != elementFlag) {
						if (fieldName == "mask" && flagIndex== 3 && flagValue == true)
							log(`${fieldName}-${flagIndex}.checked = ${flagValue};`);

						elementFlag.checked = flagValue;
					} else {
						setTimeout(() => elementFlag.checked = flagValue, 100);
					}
				}
			}
		}
	}

	if (changesReferences == null) {
		return;
	}

	if (changesReferences instanceof Map) {
		changesReferences = Object.fromEntries(changesReferences);
	}

	for (let [formId, fields] of Object.entries(changesReferences)) {
		if (fields instanceof Map) {
			fields = Object.fromEntries(fields);
		}

		for (let [fieldName, value] of Object.entries(fields)) {
			//reference-view-edit-request--state
			const id = `reference-view-${formId}--${fieldName}`;
			const element = document.getElementById(id);

			if (element == null) {
				log(`Missing element ${fieldName} in form ${formId} !`);
				continue;
			}

			if (value == null || value == undefined) {
				element.href = "#";
			} else {
				element.href = value;
			}
		}
	}
}

function updateReferences(event, changes) {
	if (changes == null) {
		return;
	}

	if (changes instanceof Map) {
		changes = Object.fromEntries(changes);
	}

	if (urlParams.get("debug") == "true") {
		console.log(changes);
	}

	for (let [formId, fields] of Object.entries(changes)) {
		if (fields instanceof Map) {
			fields = Object.fromEntries(fields);
		}

		const form = document.getElementById(formId);

		if (form == null) {
			error(`Missing form ${formId}`);
			continue;
		}

		for (let [fieldName, list] of Object.entries(fields)) {
			if (Array.isArray(list) == false) {
				error(`Content of dataviewResponse.references[${formId}][${fieldName}] is not array !`);
			}

			let element = form.elements[fieldName];

			if (element == null) {
				error(`Missing element (${fieldName}) in form ${formId}.`);
				continue;
			}

			if (element.list != null) {
				element = element.list;
				element.innerHTML = "";
			} else {
				element.innerHTML = "";
				element.appendChild(document.createElement('option'));
			}

			list.forEach(item => {
				const option = document.createElement('option');
				option.value = item;
				option.innerText = item;
				element.appendChild(option);
			});
		}
	}
}

function updateTables(event, tables) {
	if (tables == null) {
		return;
	}

	if (tables instanceof Map) {
		tables = Object.fromEntries(tables);
	}

	for (let [table_id, html] of Object.entries(tables)) {
		//data_view_show(table_id);
		const div = document.getElementById(`div-table-${table_id}`);

		if (div == null) {
			error(`Missing table ${table_id}`);
			continue;
		}

		div.innerHTML = html;
		log(`[updateTables] ${div.id}`);

		if (div.hidden == true) {
			if (urlParams.get("debug") == "true")
				log(`${div.id}.hidden = false`);
			div.hidden = false;
		}

		const div_form_id = `div-${table_id}`;
		const divForm = document.getElementById(div_form_id);

		if (divForm != null) {
			if (divForm.hidden == true) {
				if (urlParams.get("debug") == "true")
					log(`${divForm.id}.hidden = false`);
				divForm.hidden = false;
			}
		} else {
			error(`Missing divForm ${div_form_id}`);
		}
	}
}

function addEventListener(callback) {
	listeners.push(callback);
}

function sleep(ms) {
  return new Promise(resolve => setTimeout(resolve, ms));
}

function notify(text) {
	log(`[notify] : ${text}`);
	document.querySelector('#http-notify').innerHTML = text;
	document.querySelector('#http-notify').hidden = false;
}

function showStatus(text) {
	if (urlParams.get("debug") == "true") {
		log("[showStatus] : ", text);
	}

	document.querySelector('#http-error').innerHTML = "";
	document.querySelector('#http-error').hidden = true;
	document.querySelector('#http-working').innerHTML = text;
	document.querySelector('#http-working').hidden = false;
}

function hideStatus() {
	if (urlParams.get("debug") == "true") {
		log("[hideStatus]");
	}

	document.getElementById('http-working').hidden = true;
}

async function process(event, targetId, data, processViewResponse) {
	let element = null;
	let form = null;
	let module = dataViewManager;

	if (targetId.includes("#!/app/")) {
		const regEx = /#!\/app\/(?<es6>\w+\.js)/;
		const regExResult = regEx.exec(targetId);

		if (regExResult != null && regExResult.groups.es6 != null) {
			showStatus(`Carregando módulo ${regExResult.groups.es6} ...`);
			module = await import("./" + regExResult.groups.es6);
		}
	} else {
		element = document.getElementById(targetId);
		form = element.form;

		if (element.dataset.rufsModule != null) {
			showStatus(`Carregando módulo ${element.dataset.rufsModule} ...`);
			module = await import("./" + element.dataset.rufsModule);
		} else if (form != null && form.dataset.rufsModule != null) {
			showStatus(`Carregando módulo ${form.dataset.rufsModule} ...`);
			module = await import("./" + form.dataset.rufsModule);
		}
	}

	if (module == dataViewManager) {
		//showStatus("Processando...");
	}

	if (form != null) {
		//form.inert = true;
	}

	if (event.type != "keyup" && event.preventDefault != null) {
		//event.stopPropagation();
		//event.stopImmediatePropagation();
		event.preventDefault();
	}

	const params = {form_id: targetId, event: event.type, data};

	for (let i = 0; i < 100 && activeWorkingProcess != null; i++) {
		if (urlParams.get("debug") == "true")
			log(`[process] waiting latest processing is done :\n${activeWorkingProcess}`);
		await sleep(100);
	}

	if (urlParams.get("debug") == "true") {
		console.log(`[module.process()] params :`, params);
	}

	activeWorkingProcess = params;
	return module.process(params)
	.then(viewResponse => {
		if (urlParams.get("debug") == "true") {
			console.log(`[module.process()] viewResponse :`, viewResponse);
		}

		processViewResponse(viewResponse);
		return viewResponse;
	})
	.catch(err => {
		error(err);
		document.querySelector('#http-error').innerHTML = err;
		document.querySelector('#http-error').hidden = false;
		activeWorkingProcess = null;
	})
	.then(viewResponse => {
		if (form != null) {
			//form.inert = false;
		}

		activeWorkingProcess = null;
		let timeout = workingTimeout;

		if (viewResponse != null && viewResponse["workingTimeout"] != null) {
			timeout = viewResponse.workingTimeout;
		}

		setTimeout(() => hideStatus(), timeout);
	});
}

let appOnChange = async (event) => {
	function processViewResponse(viewResponse) {
		if (viewResponse instanceof Map) {
			viewResponse = Object.fromEntries(viewResponse);
		}

		if (urlParams.get("debug") == "true") {
			log(`appOnChange.updateChanges`);
		}

		updateChanges(event, viewResponse.changes, viewResponse.changesReferences);
		updateTables(event, viewResponse.tables);
		updateReferences(event, viewResponse.references);
	}

	if (urlParams.get("debug") == "true") {
		console.log(`appOnChange`, event);
	}

    let element = event.target;
	const target = element.id;

	if (element.value == null) {
		error(`appOnChange with null value in field ${target}`);
		return;
	}

	if (element.type == "number" && element.value.length == 0) {
		error(`appOnChange with empty number value in field ${target}`);
		return;
	}

	//event.stopPropagation();
	//event.preventDefault();
	//event.stopImmediatePropagation();
	let value = element.value;

	if (element.type == "checkbox") {
		value = element.checked.toString();
	}

	if (element.type == "file") {
		value = element.files;
	}

	let data = {};
	data[target] = value;

	if (urlParams.get("debug") == "true") {
		log(`[appOnChange] process : ${target}`);
	}

	await process(event, target, data, processViewResponse);
}

let appOnClick = async (event) => {
	function processViewResponse(viewResponse) {
		if (viewResponse instanceof Map) {
			viewResponse = Object.fromEntries(viewResponse);
		}

		if (urlParams.get("debug") == "true") {
			console.log(viewResponse);
		}

		let html_map = viewResponse.html;

		if (html_map instanceof Map) {
			html_map = Object.fromEntries(html_map);
		}

		for (let [form_id, html] of Object.entries(html_map)) {
			const div_id = `data_view_root-${form_id}`;
			let dataView = document.getElementById(div_id);

			if (dataView != null) {
				dataView.remove();
				dataView = null;
			}

			dataView = document.createElement("div");
			dataView.id = div_id;
			dataView.innerHTML = html;
			document.querySelector('#main').prepend(dataView);
			document.querySelector('#' + div_id).addEventListener('change', appOnChange, {passive: false});
			document.querySelector('#' + div_id).addEventListener('click', appOnClick, {passive: false});
			//document.querySelector('#' + div_id).addEventListener('keyup', appOnChange, {passive: false});

			{
				const element = document.querySelector('#apply-' + form_id);

				if (element != null) {
					//element.addEventListener('click', appOnClick);
				}
			}
		}

		if (urlParams.get("debug") == "true") {
			log(`appOnClick.updateChanges`);
		}

		updateChanges(event, viewResponse.changes, viewResponse.changesReferences);
		updateTables(event, viewResponse.tables);
		updateReferences(event, viewResponse.references);

		if (viewResponse.aggregates != null) {
			if (viewResponse.aggregates instanceof Map) {
				viewResponse.aggregates = Object.fromEntries(viewResponse.aggregates);
			}

			for (let [formId, aggregateResults] of Object.entries(viewResponse.aggregates)) {
				if (aggregateResults instanceof Map) {
					aggregateResults = Object.fromEntries(aggregateResults);
				}

				const id = `chart-aggregate--${formId}`;
				const chart = document.getElementById(id);

				if (chart == null) {
					error(`Missing chart ${id}`);
					continue;
				}

				const ctx = chart.getContext('2d');
				const xData = Array.from(Object.keys(aggregateResults));
				const yData = Array.from(Object.values(aggregateResults));

				if (aggregateChartOptions[formId] == null) {
					aggregateChartOptions[formId] = {type: 'bar', data: {labels: [], datasets: [{label: "", data: []}]}};
					aggregateChart[formId] = new Chart(ctx, aggregateChartOptions[formId]);
				}

				aggregateChartOptions[formId].data.labels = xData;
				aggregateChartOptions[formId].data.datasets[0].data = yData;
				aggregateChart[formId].update();
			}
		}

		if (viewResponse.forms != null) {
			if (viewResponse.forms instanceof Map) {
				viewResponse.forms = Object.fromEntries(viewResponse.forms);
			}

			for (let [form_id, form_state] of Object.entries(viewResponse.forms)) {
				if (form_state instanceof Map) {
					form_state = Object.fromEntries(form_state);
				}

				const data_view_root_id = `data_view_root-${form_id}`;
				const data_view_root = document.getElementById(data_view_root_id);
				const form = document.getElementById(form_id);
				const fieldset_id = `fieldset-${form_id}`;
				const fieldset = document.getElementById(fieldset_id);

				if (form_state.hidden != null) {
					if (data_view_root != null) {
						data_view_root.hidden = form_state.hidden;
					} else {
						error(`Missing data_view_root ${form_id}`);
					}

					let data_view_id = `div-${form_id}`;
					let data_view = document.getElementById(data_view_id);

					if (data_view != null) {
						data_view.hidden = form_state.hidden;
					} else {
						error(`Missing data_view ${data_view_id}`);
					}

					if (form != null) {
						form.hidden = form_state.hidden;
					} else {
						error(`Missing form ${form_id}`);
					}
				}

				if (fieldset != null) {
					if (form_state.disabled == false && fieldset.disabled != false) {
						fieldset.disabled = false;
					}

					if (form_state.disabled == true && fieldset.disabled != true) {
						fieldset.disabled = true;
					}
				} else {
					error(`Missing fieldset ${fieldset_id}`);
				}
			}
		}
	}

    let element = event.target;

	if (["button", "i", "a"].includes(element.localName) == false && element.href == null) {
		return;
	}

	//element.focus();
	// TODO : remover após resolver o problemar do webdriver retornar o "fieldset" ao invés do "button".
	if (element.id != null && element.id.startsWith("fieldset")) {
		const id = element.id.replace("fieldset", "apply");
		element = document.getElementById(id);

		if (element == null) {
			http_log.innerHTML = `missing ${id}, ${http_log.innerHTML}`;
			return;
		}
	}

	if (element.id != null && element.id.length > 0) {
		http_log.innerHTML = `c:#${element.id}, ${http_log.innerHTML}`;
	} else if (element.localName != null && element.localName.length > 0) {
		http_log.innerHTML = `c:t:${element.localName}, ${http_log.innerHTML}`;
	} else {
		http_log.innerHTML = `c:?, ${http_log.innerHTML}`;
	}

	if (["i"].includes(element.localName)) {
		element = element.parentElement;
	}

	if (["button"].includes(element.localName) == false && element.href == null) {
		return;
	}

	if (["button", "a"].includes(element.localName) && element.dataset != null && element.dataset.bsToggle != null) {
		return;
	}

	if (element.type == "text") {
		return;
	}

	let target = element.id;

	if (element.href != null && element.href.includes("#!/app/")) {
		const posIni = element.href.indexOf("#!/app/");
		lastClickHash = element.href.substring(posIni);
		target = lastClickHash;
	}

	if (target == null || target.startsWith("menu-")) {
		return;
	}

	http_log.innerHTML = `..., ${http_log.innerHTML}`;

	if (urlParams.get("debug") == "true") {
		log(`[appOnClick] process : ${target}`);
	}

	showStatus("Processando...");
	await process(event, target, {}, processViewResponse);
}

function processLoginResponse(login_response, data_view_manager) {
	// {menu, path, jwt_header}
	loginResponse = login_response;
	dataViewManager = data_view_manager;
	const regExMenuSearch = /\.(new|view|edit|search)(\?)?/;
	const regExMenuReplace = "/$1$2";

	const addToParent = (menu, list) => {
		if (menu instanceof Map) {
			menu = Object.fromEntries(menu);
		}

		for (let [name, field] of Object.entries(menu)) {
			if (typeof field === 'object') {
				list.push(
				`<li class='nav-item dropdown'><a class='nav-link dropdown-toggle' href='#' role='button' data-bs-toggle="dropdown" aria-expanded='false' id="menu-${name}">${name}</a><ul class='dropdown-menu'>`);
				addToParent(field, list);
				list.push(`</ul>\n</li>`);
			} else {
				let schema = field./*replaceAll("/", ".").*/replace(regExMenuSearch, regExMenuReplace);
				list.push(`<li><a class='dropdown-item' href='#!/app/${schema}'>${name}</a></li>\n`);
			}
		}
	};

	if (login_response instanceof Map) {
		login_response = Object.fromEntries(login_response);
	}

	let list = [];
	list.push(`<ul class='nav nav-pills'>`);
	addToParent(login_response.menu, list);
	list.push(`<li class='nav-item'><a class='nav-link' href='#!/app/logout'>Sair</a></li>\n`);
	list.push(`</ul>`);
	const str = list.join("\n");
	let div = document.createElement("div");
	div.innerHTML = str;
	//div.addEventListener('click', appOnClick);
	document.querySelector('#menu').appendChild(div);
	let schema = login_response.path./*replaceAll("/", ".").*/replace(regExMenuSearch, regExMenuReplace);

	for (let element of document.querySelectorAll(`a[href='#!/app/${schema}']`)) {
		element.click();
	}

	// History API.
	window.addEventListener('hashchange', function() {
		if (window.location.hash == lastClickHash) {
			lastClickHash = null;
			return;
		}

		if (window.location.hash == "#!/app/logout") {
			localStorage.clear();
			sessionStorage.clear();
			indexedDB.databases().then(dbs => {
				dbs.forEach(db => {
					if (db.name) indexedDB.deleteDatabase(db.name);
				});
			}).
			then(() => caches.keys().then(cacheNames => Promise.all(cacheNames.map(name => caches.delete(name))))).
			then(() => window.location.reload());
			return;
		}

		if (urlParams.get("debug") == "true") {
			log(`URL hash changed to : ${window.location.hash}`);
		}

		let event = {target: {href: window.location.hash, id: "", localName: "a"}, type: "click"};
		log(`hashchange : ${window.location.hash}`);
		document.querySelector('#http-notify').hidden = true;
		appOnClick(event);
	});

	window.rufs_js_callback = function(event_str) {
		const camelToSnake = (str) => {
			return str.replace(/([a-z])([A-Z])/g, '$1_$2').toLowerCase();
		};

		notify(event_str);
/*
    // {"service":"request","action":"notify","primaryKey":{"id":2}}
*/
		const event = JSON.parse(event_str);
		const schema = camelToSnake(event.service);
		const id = `div-table-search-${schema}`;
		const element = document.getElementById(id);

		if (element != null && element.hidden == false) {
			const element = {href: `#!/app/${schema}/search`};
			const event = {target: element, type: "click"};
			appOnClick(event);
		}

		for (let callback of listeners) {
			setTimeout(() => callback(event_str), 1000);
		}
	}
}

export {addEventListener, processLoginResponse, appOnClick, appOnChange, showStatus, dataViewManager, loginResponse, log};
