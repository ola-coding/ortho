// Process view: one scenario, the software making a cappuccino.
package MakeCappuccinoScenario {
    doc /* The user picks a cappuccino on the panel; the recipe engine heats the
         * water, brews, heats on to steam, and froths, in turn. */

    private import Apis::*;
    private import StandardViewDefinitions::*;

    // The lifelines are the user and the modules of implementation.sysml; each
    // message is an item one of their APIs carries.
    occurrence def MakeCappuccino {
        part user : SystemUseCases::User;
        part ui : Application::UiApp;
        part recipe : Application::RecipeEngine;
        part temperature : Control::TemperatureController;
        part brew : Control::BrewController;
        part milk : Control::MilkController;

        message selectCappuccino from user to ui;
        then message startBeverage of BeverageRecipe from ui to recipe;
        then message heatTo of TempSetpoint from recipe to temperature;
        then message atTemperature from temperature to recipe;
        then message grindAndBrew of DoseSetting from recipe to brew;
        then message extractShot from brew to brew;
        then message shotComplete from brew to recipe;
        then message heatToSteam of TempSetpoint from recipe to temperature;
        then message atSteamTemperature from temperature to recipe;
        then message frothMilk of MilkSetting from recipe to milk;
        then message milkFrothed from milk to recipe;
        then message beverageReady from recipe to ui;
    }

    view 'Process view — Coffee Machine' : SequenceView {
        expose MakeCappuccino;
    }
}
