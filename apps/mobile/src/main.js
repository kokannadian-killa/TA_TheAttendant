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

import { Capacitor } from '@capacitor/core'
import { App } from './App.js'
import { TaMobile } from './plugins/taMobile.js'

const platform = Capacitor.getPlatform()
console.log('T.A. running on:', platform)

document.getElementById('app').innerHTML = App.render()
App.init(platform, TaMobile)
