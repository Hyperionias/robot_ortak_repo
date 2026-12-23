#pragma once
#include <Arduino.h>
#include "types.h"

class LqrController {
public:
    void reset();
    void startMove(float deltaX, float deltaPsi, float durationSec);
    void stopMove();   // yorungeyi iptal et, referansi o anki degerinde dondur
    void nudgeRef(float stepX, float stepPsi);
    void updateTrajectory(float dt);
    void setLastApplied(float T_sum, float T_diff);   // anti-windup: uygulanan (doymus) tork
    void computeControl(const StateVector& st, float& outTSum, float& outTDiff);

    CommandTarget getCurrentRef() const { return { _xRefCurr, _psiRefCurr }; }
    bool          isTrajectoryActive() const { return _trajActive; }
    MotionDir     getActiveMotionDir() const { return _activeDir; }

private:
    float     _uHistD[2] = {0.0f, 0.0f};
    float     _uHistY[2] = {0.0f, 0.0f};

    float     _xStart = 0.0f, _xGoal = 0.0f, _xRefCurr = 0.0f;
    float     _psiStart = 0.0f, _psiGoal = 0.0f, _psiRefCurr = 0.0f;
    float     _trajElapsed = 0.0f;
    float     _trajDuration = 0.0f;
    bool      _trajActive = false;
    MotionDir _activeDir = MotionDir::NONE;
};
